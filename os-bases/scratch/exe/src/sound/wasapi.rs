//! WASAPI: the devices there are (mmdevapi), a program's stream on one of them, and how loud it all is.

use std::sync::{atomic::{AtomicBool, Ordering::*}, Mutex, Once, OnceLock};

use super::{format, id_of, pulse::{self, Device, Format, Kind, Stream}, written};
use crate::{com::{self, *}, k32, ole::{self, Variant}, run, win::*};

const ENUMERATOR: Guid = guid("BCDE0395-E52F-467C-8E3D-C4579291692E");
pub fn class(c: &Guid) -> Option<Maker> { (*c == ENUMERATOR).then_some(enumerator as Maker) }
unsafe fn enumerator(iid: *const Guid, out: *mut usize) -> Hr { hand(Enumerator, [&DEVICES], iid, out) }

const NOT_BEGUN: Hr = bad(0x8889_0001);
const BEGUN: Hr = bad(0x8889_0002);
const WRONG_WAY: Hr = bad(0x8889_0003);
const NO_DEVICE: Hr = bad(0x8889_0004);
const RUNS: Hr = bad(0x8889_0005);
const TOO_MUCH: Hr = bad(0x8889_0006);
const NOT_NOW: Hr = bad(0x8889_0007);
const FORMAT: Hr = bad(0x8889_0008);
const SIZE: Hr = bad(0x8889_0009);
const PENDING: Hr = bad(0x8889_000b);
const NOT_ALONE: Hr = bad(0x8889_000e);
const NO_EVENT_WANTED: Hr = bad(0x8889_0011);
const NO_EVENT: Hr = bad(0x8889_0014);
const PERIOD: Hr = bad(0x8889_0020);
const NOTHING_NEW: Hr = 0x0889_0001;

// ---- devices
fn id(d: &Device) -> String { format!("{{0.0.{}.00000000}}.{}", d.record as u8, id_of(&d.name).to_string().to_lowercase()) }

struct Enumerator;
face! { DEVICES for Enumerator: [guid("A95664D2-9614-4F35-A746-DE8DB63617E6")] {
    fn EnumAudioEndpoints(me, flow: u32, state: u32, out: *mut usize) -> Hr {
        if out.is_null() { return POINTER }
        *out = 0;
        if flow > 2 || state == 0 || state & !15 != 0 { return ARGUMENT }
        // (all we know of are plugged in and on)
        let all = if state & 1 == 0 { Vec::new() } else { pulse::server().map(|s| s.devices().all).unwrap_or_default().into_iter().filter(|d| flow == 2 || d.record == (flow == 1)).collect() };
        *out = make(Collection(all), [&COLLECTION]).given(0);
        OK
    }
    fn GetDefaultAudioEndpoint(me, flow: u32, role: u32, out: *mut usize) -> Hr {
        if out.is_null() { return POINTER }
        *out = 0;
        if flow > 1 || role > 2 { return ARGUMENT }
        match pulse::server().and_then(|s| s.devices().usual(flow == 1).cloned()) { Some(d) => { *out = make(Endpoint(d), [&DEVICE, &END]).given(0); OK } None => NOT_FOUND }
    }
    fn GetDevice(me, said: *const u16, out: *mut usize) -> Hr {
        if out.is_null() || said.is_null() { return POINTER }
        *out = 0;
        let t = wide(said);
        match pulse::server().and_then(|s| s.devices().all.into_iter().find(|d| id(d).eq_ignore_ascii_case(&t))) { Some(d) => { *out = make(Endpoint(d), [&DEVICE, &END]).given(0); OK } None => NOT_FOUND }
    }
    fn RegisterEndpointNotificationCallback(me, who: usize) -> Hr { let Some(t) = Theirs::keep(who) else { return POINTER }; watch(Watcher::Devices(t)); OK }
    fn UnregisterEndpointNotificationCallback(me, who: usize) -> Hr { if unwatch(who) { OK } else { NOT_FOUND } }
} }

struct Collection(Vec<Device>);
face! { COLLECTION for Collection: [guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E")] {
    fn GetCount(me, n: *mut u32) -> Hr { if n.is_null() { return POINTER } *n = me.0.len() as u32; OK }
    fn Item(me, i: u32, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = 0; match me.0.get(i as usize) { Some(d) => { *out = make(Endpoint(d.clone()), [&DEVICE, &END]).given(0); OK } None => ARGUMENT } }
} }

struct Endpoint(Device);
const CLIENTS: [Guid; 3] = [guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), guid("726778CD-F60A-4EDA-82DE-E47610CD78AA"), guid("7ED4EE07-8E67-4CD4-8C1A-2B7A5987AD42")];
const MANAGERS: [Guid; 2] = [guid("BFA971F1-4D5E-40BB-935E-967039BFBEE4"), guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F")];
const VOLUMES: [Guid; 2] = [guid("5CDF2C82-841E-4546-9722-0CF74078229A"), guid("66E11784-F695-4F28-A505-A7080081A78F")];
face! { DEVICE for Endpoint: [guid("D666063F-1587-4E43-81F1-B948E807363F")] {
    fn Activate(me, iid: *const Guid, kind: u32, with: usize, out: *mut usize) -> Hr {
        if out.is_null() || iid.is_null() { return POINTER }
        *out = 0;
        let (d, i) = (me.0.clone(), *iid);
        if CLIENTS.contains(&i) { hand(Client { device: d, open: OnceLock::new(), stage: Mutex::default(), busy: Mutex::new(()) }, [&CLIENT, &RENDER, &CAPTURE, &CLOCK, &CLOCK2, &EACH, &CHANNELS], iid, out) }
        else if MANAGERS.contains(&i) { hand(Manager, [&MANAGER], iid, out) }
        else if VOLUMES.contains(&i) { hand(Endpoint(d), [&VOLUME], iid, out) }
        else if let Some(r) = super::ds::on_device(&d, iid, out) { r }
        else { NO_FACE }
    }
    fn OpenPropertyStore(me, access: u32, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = make(Facts(me.0.clone()), [&FACTS]).given(0); OK }
    fn GetId(me, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = keep_text(&id(&me.0)); OK }
    fn GetState(me, out: *mut u32) -> Hr { if out.is_null() { return POINTER } *out = match pulse::server() { Some(s) if s.devices().all.iter().any(|d| d.name == me.0.name) => 1, _ => 4 }; OK }
} }
face! { END for Endpoint: [guid("1BE09788-6894-4089-8586-9A2A6C265AC5")] {
    fn GetDataFlow(me, out: *mut u32) -> Hr { if out.is_null() { return POINTER } *out = me.0.record as u32; OK }
} }

struct Facts(Device);
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Key(Guid, u32);
const NAME: Guid = guid("A45C254E-DF1C-4EFD-8020-67D146A850E0");
const CARD: Guid = guid("026E516E-B814-414B-83CD-856D6FEF4822");
const AUDIO_END: Guid = guid("1DA5D803-D492-4EDD-8C23-E0C0FFEE7F0E");
const ENGINE: Guid = guid("F19F064D-082C-4E27-BC73-6882A1BB8E4C");
const KEYS: [Key; 6] = [Key(NAME, 14), Key(NAME, 2), Key(CARD, 2), Key(AUDIO_END, 0), Key(AUDIO_END, 4), Key(ENGINE, 0)];
impl Facts {
    unsafe fn value(&self, k: &Key) -> Variant {
        let d = &self.0;
        let v = |kind: u16, value: usize, more: usize| Variant { kind, rest: [0; 3], value, more };
        let text = |t: &str| v(31, keep_text(t), 0);
        match (k.0, k.1) {
            (NAME, 14) | (NAME, 2) | (CARD, 2) => text(&d.says),
            (AUDIO_END, 0) => { let n = format!("{} {}", d.name, d.says).to_lowercase(); v(19, if n.contains("hdmi") || n.contains("displayport") { 9 } else if n.contains("headset") { 5 } else if d.record { 4 } else if n.contains("headphone") { 3 } else { 1 }, 0) }
            (AUDIO_END, 4) => text(&id_of(&d.name).to_string()),
            (ENGINE, 0) => { let b = written(&mix(d)); v(65, b.len(), keep_bytes(&b)) }
            _ => v(0, 0, 0),
        }
    }
}
face! { FACTS for Facts: [guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99")] {
    fn GetCount(me, n: *mut u32) -> Hr { *n = KEYS.len() as u32; OK }
    fn GetAt(me, i: u32, k: *mut Key) -> Hr { match KEYS.get(i as usize) { Some(x) => { *k = *x; OK } None => ARGUMENT } }
    fn GetValue(me, k: *const Key, out: *mut u8) -> Hr { if k.is_null() || out.is_null() { return POINTER } ole::set(out, &me.value(&*k)); OK }
    fn SetValue(me, k: *const Key, v: *const u8) -> Hr { bad(0x8003_0005) }
    fn Commit(me) -> Hr { OK }
} }

// ---- telling the program what changed: devices that come and go, the usual one, how loud one is
enum Watcher { Devices(Theirs), Volume(Theirs, String) }
impl Watcher { fn at(&self) -> usize { match self { Watcher::Devices(t) | Watcher::Volume(t, _) => t.at() } } }
static WATCHERS: Mutex<Vec<Watcher>> = Mutex::new(Vec::new());
fn watch(w: Watcher) {
    static ONE: Once = Once::new();
    WATCHERS.lock().unwrap().push(w);
    // (it calls into the program, so it's a thread as the program's own are)
    if let Some(s) = pulse::server() { ONE.call_once(|| { s.devices(); let _ = run::thread(watching as *const () as usize, 0, 0, |_| {}, |_| {}); }); }
}
fn unwatch(p: usize) -> bool { let gone = { let mut w = WATCHERS.lock().unwrap(); w.iter().position(|x| x.at() == p).map(|i| w.remove(i)) }; gone.is_some() }
unsafe extern "win64" fn watching(_: usize) -> u32 {
    let Some(s) = pulse::server() else { return 0 };
    let (mut seen, mut was) = (0, s.devices());
    loop {
        s.until_changed(&mut seen);
        // (one thing plugged in is several changes: they're told together)
        std::thread::sleep(std::time::Duration::from_millis(50));
        let now = s.devices();
        let who: Vec<(Theirs, Option<String>)> = WATCHERS.lock().unwrap().iter().map(|w| match w { Watcher::Devices(t) => (t.clone(), None), Watcher::Volume(t, n) => (t.clone(), Some(n.clone())) }).collect();
        let text = |t: String| Low::text(&t);
        for (t, which) in &who {
            let t = t.at();
            if let Some(n) = which {
                let (a, b) = (was.all.iter().find(|d| d.name == *n), now.all.iter().find(|d| d.name == *n));
                if let (Some(a), Some(b)) = (a, b) { if (a.volume, a.mute) != (b.volume, b.mute) { loudness(t, b, std::ptr::null()); } }
                continue;
            }
            for d in now.all.iter().filter(|d| !was.all.iter().any(|x| x.name == d.name)) { let n = text(id(d)); ask!(t, 4, (*const u16) -> Hr, n.at() as *const u16); ask!(t, 3, (*const u16, u32) -> Hr, n.at() as *const u16, 1); }
            for d in was.all.iter().filter(|d| !now.all.iter().any(|x| x.name == d.name)) { let n = text(id(d)); ask!(t, 3, (*const u16, u32) -> Hr, n.at() as *const u16, 4); ask!(t, 5, (*const u16) -> Hr, n.at() as *const u16); }
            for record in [false, true] {
                let (a, b) = (was.usual(record), now.usual(record));
                if a.map(|d| &d.name) == b.map(|d| &d.name) { continue }
                let n = b.map(|d| text(id(d)));
                for role in 0..3 { ask!(t, 6, (u32, u32, *const u16) -> Hr, record as u32, role, n.as_ref().map_or(std::ptr::null(), |n| n.at() as *const u16)); }
            }
        }
        was = now;
    }
}
/// AUDIO_VOLUME_NOTIFICATION_DATA to one who asked for it.
unsafe fn loudness(t: usize, d: &Device, why: *const Guid) {
    #[repr(C)]
    struct Note { why: Guid, mute: i32, volume: f32, n: u32, each: [f32; 32] }
    let n = Note { why: if why.is_null() { Guid::default() } else { *why }, mute: d.mute as i32, volume: d.volume, n: d.channels as u32, each: [d.volume; 32] };
    ask!(t, 3, (*const Note) -> Hr, &n);
}

// ---- how loud a device is
const LOWEST: f32 = -65.25;
/// The slider's place as decibels and back: PulseAudio's own curve, which Windows' is close to.
fn db(v: f32) -> f32 { if v <= 0.0 { LOWEST } else { (60.0 * v.log10()).max(LOWEST) } }
fn place(db: f32) -> f32 { if db <= LOWEST { 0.0 } else { 10f32.powf(db / 60.0).min(1.0) } }
impl Endpoint {
    fn now(&self) -> Option<Device> { pulse::server()?.devices().all.into_iter().find(|d| d.name == self.0.name) }
    unsafe fn change(&self, v: Option<f32>, m: Option<bool>, why: *const Guid) -> Hr {
        if v.is_some_and(|v| !(0.0..=1.0).contains(&v)) { return ARGUMENT }
        if !pulse::server().is_some_and(|s| s.device_volume(&self.0, v, m)) { return NO_DEVICE }
        // (only who did it can say why: the others are told when the system says it changed)
        if !why.is_null() { if let Some(d) = self.now() { let who: Vec<Theirs> = WATCHERS.lock().unwrap().iter().filter_map(|w| match w { Watcher::Volume(t, n) if *n == d.name => Some(t.clone()), _ => None }).collect(); for t in who { loudness(t.at(), &d, why); } } }
        OK
    }
}
face! { VOLUME for Endpoint: [VOLUMES[0], VOLUMES[1]] {
    fn RegisterControlChangeNotify(me, who: usize) -> Hr { let Some(t) = Theirs::keep(who) else { return POINTER }; watch(Watcher::Volume(t, me.0.name.clone())); OK }
    fn UnregisterControlChangeNotify(me, who: usize) -> Hr { unwatch(who); OK }
    fn GetChannelCount(me, n: *mut u32) -> Hr { *n = me.0.channels as u32; OK }
    fn SetMasterVolumeLevel(me, v: f32, why: *const Guid) -> Hr { me.change(Some(place(v)), None, why) }
    fn SetMasterVolumeLevelScalar(me, v: f32, why: *const Guid) -> Hr { me.change(Some(v), None, why) }
    fn GetMasterVolumeLevel(me, v: *mut f32) -> Hr { match me.now() { Some(d) => { *v = db(d.volume); OK } None => NO_DEVICE } }
    fn GetMasterVolumeLevelScalar(me, v: *mut f32) -> Hr { match me.now() { Some(d) => { *v = d.volume.min(1.0); OK } None => NO_DEVICE } }
    fn SetChannelVolumeLevel(me, n: u32, v: f32, why: *const Guid) -> Hr { NOT_DONE }
    fn SetChannelVolumeLevelScalar(me, n: u32, v: f32, why: *const Guid) -> Hr { NOT_DONE }
    fn GetChannelVolumeLevel(me, n: u32, v: *mut f32) -> Hr { match me.now() { Some(d) => { *v = db(d.volume); OK } None => NO_DEVICE } }
    fn GetChannelVolumeLevelScalar(me, n: u32, v: *mut f32) -> Hr { match me.now() { Some(d) => { *v = d.volume.min(1.0); OK } None => NO_DEVICE } }
    fn SetMute(me, m: i32, why: *const Guid) -> Hr { me.change(None, Some(m != 0), why) }
    fn GetMute(me, m: *mut i32) -> Hr { match me.now() { Some(d) => { *m = d.mute as i32; OK } None => NO_DEVICE } }
    fn GetVolumeStepInfo(me, at: *mut u32, of: *mut u32) -> Hr { match me.now() { Some(d) => { *at = (d.volume.min(1.0) * 50.0).round() as u32; *of = 51; OK } None => NO_DEVICE } }
    fn VolumeStepUp(me, why: *const Guid) -> Hr { match me.now() { Some(d) => me.change(Some((d.volume + 0.02).clamp(0.0, 1.0)), None, why), None => NO_DEVICE } }
    fn VolumeStepDown(me, why: *const Guid) -> Hr { match me.now() { Some(d) => me.change(Some((d.volume - 0.02).clamp(0.0, 1.0)), None, why), None => NO_DEVICE } }
    fn QueryHardwareSupport(me, m: *mut u32) -> Hr { *m = 0; OK }
    fn GetVolumeRange(me, a: *mut f32, b: *mut f32, step: *mut f32) -> Hr { (*a, *b, *step) = (LOWEST, 0.0, 0.03125); OK }
    fn GetVolumeRangeChannel(me, n: u32, a: *mut f32, b: *mut f32, step: *mut f32) -> Hr { (*a, *b, *step) = (LOWEST, 0.0, 0.03125); OK }
} }

// ---- a stream
fn mix(d: &Device) -> Format { Format { kind: Kind::F32, rate: d.rate.clamp(8000, 384_000), channels: d.channels.clamp(1, 8), mask: 0 } }

struct Open { stream: Stream, each: u32, by_event: bool, event: AtomicBool }
#[derive(Default)]
struct Stage { room: Option<Low>, frames: usize, out: bool, at: u64, lost: bool }
impl Stage { fn at(&self) -> usize { self.room.as_ref().map_or(0, Low::at) } }
struct Client { device: Device, open: OnceLock<Open>, stage: Mutex<Stage>, busy: Mutex<()> }

fn now() -> u64 { let mut t = 0i64; unsafe { k32::QueryPerformanceCounter(&mut t); } t as u64 }

impl Client {
    /// The stream, or why there is none. (a macro's job in C: `?` doesn't go through a face's own answer)
    fn stream(&self) -> Result<&Open, Hr> { self.open.get().ok_or(NOT_BEGUN) }
    unsafe fn begin(&self, flags: u32, frames: impl Fn(&Format) -> Option<(usize, u32)>, p: *const u8) -> Hr {
        let _one = self.busy.lock().unwrap();
        if self.open.get().is_some() { return BEGUN }
        let back = flags & 0x2_0000 != 0;
        if back && self.device.record { return WRONG_WAY }
        let Some(f) = format(p) else { return FORMAT };
        let Some((frames, each)) = frames(&f) else { return PERIOD };
        let Some(s) = pulse::server() else { return NO_DEVICE };
        // The usual device is meant as "the usual one": then the sound goes along when another becomes it.
        let usual = s.devices().usual(self.device.record).is_some_and(|d| d.name == self.device.name);
        let Some(stream) = Stream::new(f, frames, each, self.device.record || back, back, (!usual).then(|| self.device.name.clone())) else { return NO_DEVICE };
        self.stage.lock().unwrap().room = Some(Low::room(frames * f.frame()));
        let _ = self.open.set(Open { stream, each, by_event: flags & 0x4_0000 != 0, event: AtomicBool::new(false) });
        OK
    }
}
macro_rules! open { ($me:expr) => { match $me.stream() { Ok(o) => o, Err(e) => return e } } }

face! { CLIENT for Client: [CLIENTS[0], CLIENTS[1], CLIENTS[2]] {
    fn Initialize(me, mode: u32, flags: u32, time: i64, period: i64, p: *const u8, session: *const Guid) -> Hr {
        if p.is_null() { return POINTER }
        // (as on a PC where the switch "allow programs to take exclusive control" is off: they then share, as all programs must be able to)
        if mode == 1 { return NOT_ALONE }
        if mode > 1 || time < 0 { return ARGUMENT }
        me.begin(flags, |f| {
            let each = f.rate.div_ceil(100);
            let asked = (time.min(100_000_000) as u64 * f.rate as u64).div_ceil(10_000_000) as usize;
            Some((asked.max(each as usize * 2 + each as usize / 5), each))
        }, p)
    }
    fn GetBufferSize(me, n: *mut u32) -> Hr { let o = open!(me); if n.is_null() { return POINTER } *n = o.stream.frames as u32; OK }
    fn GetStreamLatency(me, t: *mut i64) -> Hr { let o = open!(me); if t.is_null() { return POINTER } *t = o.stream.usual_delay().as_nanos() as i64 / 100; OK }
    fn GetCurrentPadding(me, n: *mut u32) -> Hr { let o = open!(me); if n.is_null() { return POINTER } *n = o.stream.waiting() as u32; OK }
    fn IsFormatSupported(me, mode: u32, p: *const u8, close: *mut usize) -> Hr {
        if p.is_null() { return POINTER }
        if mode == 1 { return NOT_ALONE }
        if close.is_null() { return POINTER }
        *close = 0;
        // (the system turns every rate and every number of speakers into the device's)
        if format(p).is_some() { return OK }
        *close = keep_bytes(&written(&mix(&me.device)));
        NO
    }
    fn GetMixFormat(me, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = keep_bytes(&written(&mix(&me.device))); OK }
    fn GetDevicePeriod(me, usual: *mut i64, least: *mut i64) -> Hr { if usual.is_null() && least.is_null() { return POINTER } if !usual.is_null() { *usual = 100_000; } if !least.is_null() { *least = 30_000; } OK }
    fn Start(me) -> Hr { let o = open!(me); if o.stream.running() { return RUNS } if o.by_event && !o.event.load(SeqCst) { return NO_EVENT } o.stream.start(); OK }
    fn Stop(me) -> Hr { let o = open!(me); if !o.stream.running() { return NO } o.stream.stop(); OK }
    fn Reset(me) -> Hr { let o = open!(me); if o.stream.running() { return RUNS } let mut s = me.stage.lock().unwrap(); if s.out { return PENDING } s.frames = 0; o.stream.reset(); OK }
    fn SetEventHandle(me, h: Handle) -> Hr { let o = open!(me); if h == 0 { return ARGUMENT } if !o.by_event { return NO_EVENT_WANTED } o.stream.set_event(h); o.event.store(true, SeqCst); OK }
    fn GetService(me, iid: *const Guid, out: *mut usize) -> Hr {
        if out.is_null() || iid.is_null() { return POINTER }
        *out = 0;
        let o = open!(me);
        let record = me.device.record || o.stream.is_record();
        if RENDER.ids.contains(&*iid) && record || CAPTURE.ids.contains(&*iid) && !record { return WRONG_WAY }
        if SIMPLE.ids.contains(&*iid) || CONTROL.ids.contains(&*iid) { return hand(Session, [&CONTROL, &SIMPLE], iid, out) }
        if CLIENT.ids.contains(&*iid) { return NO_FACE }
        com::query(me.at(0) as *const Face, iid, out)
    }
    fn IsOffloadCapable(me, kind: u32, out: *mut i32) -> Hr { *out = 0; OK }
    fn SetClientProperties(me, p: *const u32) -> Hr { if me.open.get().is_some() { return BEGUN } if p.is_null() { return POINTER } if *p < 12 { return ARGUMENT } if *p.add(1) != 0 { return bad(0x8889_0022) } OK }
    fn GetBufferSizeLimits(me, p: *const u8, by_event: i32, least: *mut i64, most: *mut i64) -> Hr { bad(0x8889_0022) }
    fn GetSharedModeEnginePeriod(me, p: *const u8, usual: *mut u32, step: *mut u32, least: *mut u32, most: *mut u32) -> Hr {
        let Some(f) = format(p) else { return FORMAT };
        let each = f.rate / 100;
        // (3 ms is what this way still does without cracks: less than that isn't promised)
        (*usual, *step, *least, *most) = (each, (f.rate / 1000).max(1), (f.rate / 1000).max(1) * 3, each);
        OK
    }
    fn GetCurrentSharedModeEnginePeriod(me, out: *mut usize, n: *mut u32) -> Hr { let m = mix(&me.device); *out = keep_bytes(&written(&m)); *n = m.rate / 100; OK }
    fn InitializeSharedAudioStream(me, flags: u32, each: u32, p: *const u8, session: *const Guid) -> Hr {
        if p.is_null() { return POINTER }
        me.begin(flags, |f| { let ms = (f.rate / 1000).max(1); (each >= ms * 3 && each <= f.rate.div_ceil(100) && each % ms == 0 || each == f.rate.div_ceil(100)).then_some((each as usize * 2 + each as usize / 5, each)) }, p)
    }
} }

face! { RENDER for Client: [guid("F294ACFC-3146-4483-A7BF-ADDCA7C260E2")] {
    fn GetBuffer(me, n: u32, out: *mut usize) -> Hr {
        if out.is_null() { return POINTER }
        *out = 0;
        let o = open!(me);
        let mut s = me.stage.lock().unwrap();
        if s.out { return NOT_NOW }
        if n as usize > o.stream.frames - o.stream.waiting().min(o.stream.frames) { return TOO_MUCH }
        if n == 0 { return OK }
        (s.out, s.frames) = (true, n as usize);
        *out = s.at();
        OK
    }
    fn ReleaseBuffer(me, n: u32, flags: u32) -> Hr {
        let o = open!(me);
        let mut s = me.stage.lock().unwrap();
        if n == 0 { s.out = false; return OK }
        if !s.out { return NOT_NOW }
        if n as usize > s.frames { return SIZE }
        s.out = false;
        let k = n as usize * o.stream.format.frame();
        let b = std::slice::from_raw_parts_mut(s.at() as *mut u8, k);
        if flags & 2 != 0 { b.fill(if o.stream.format.kind == Kind::U8 { 128 } else { 0 }); }
        o.stream.write(b);
        OK
    }
} }

face! { CAPTURE for Client: [guid("C8ADBD64-E71E-48A0-A4DE-185C395CD317")] {
    fn GetBuffer(me, out: *mut usize, n: *mut u32, flags: *mut u32, at: *mut u64, when: *mut u64) -> Hr {
        if out.is_null() || n.is_null() || flags.is_null() { return POINTER }
        (*out, *n, *flags) = (0, 0, 0);
        let o = open!(me);
        let mut s = me.stage.lock().unwrap();
        if s.out { return NOT_NOW }
        if s.frames == 0 {
            if o.stream.waiting() < o.each as usize { return NOTHING_NEW }
            let (b, at, lost) = o.stream.read(o.each as usize);
            std::ptr::copy_nonoverlapping(b.as_ptr(), s.at() as *mut u8, b.len());
            (s.frames, s.at, s.lost) = (b.len() / o.stream.format.frame(), at, lost);
        }
        s.out = true;
        (*out, *n, *flags) = (s.at(), s.frames as u32, s.lost as u32);
        if !at.is_null() { *at = s.at; }
        if !when.is_null() { *when = now() - (o.stream.waiting() + s.frames) as u64 * 10_000_000 / o.stream.format.rate as u64; }
        OK
    }
    fn ReleaseBuffer(me, n: u32) -> Hr {
        let mut s = me.stage.lock().unwrap();
        if !s.out { return if n == 0 { OK } else { NOT_NOW } }
        // (all of it or nothing: nothing means it wants the same again)
        if n != 0 && n as usize != s.frames { return SIZE }
        s.out = false;
        if n != 0 { s.frames = 0; }
        OK
    }
    fn GetNextPacketSize(me, n: *mut u32) -> Hr { let o = open!(me); if n.is_null() { return POINTER } let s = me.stage.lock().unwrap(); *n = if s.frames > 0 { s.frames as u32 } else if o.stream.waiting() >= o.each as usize { o.each } else { 0 }; OK }
} }

face! { CLOCK for Client: [guid("CD63314F-3FBA-4A1B-812C-EF96358728E7")] {
    fn GetFrequency(me, f: *mut u64) -> Hr { let o = open!(me); if f.is_null() { return POINTER } *f = o.stream.format.rate as u64; OK }
    fn GetPosition(me, at: *mut u64, when: *mut u64) -> Hr { let o = open!(me); if at.is_null() { return POINTER } *at = o.stream.heard(); if !when.is_null() { *when = now(); } OK }
    fn GetCharacteristics(me, c: *mut u32) -> Hr { if c.is_null() { return POINTER } *c = 1; OK }
} }
face! { CLOCK2 for Client: [guid("6F49FF73-6727-49AC-A008-D98CF5E70048")] {
    fn GetDevicePosition(me, at: *mut u64, when: *mut u64) -> Hr { let o = open!(me); if at.is_null() { return POINTER } *at = o.stream.heard(); if !when.is_null() { *when = now(); } OK }
} }

impl Client {
    unsafe fn set_one(&self, i: u32, v: f32) -> Hr { let o = match self.stream() { Ok(o) => o, Err(e) => return e }; let mut g = o.stream.gains(); if !(0.0..=1.0).contains(&v) { return ARGUMENT } let Some(x) = g.get_mut(i as usize) else { return ARGUMENT }; *x = v; o.stream.set_gains(&g); OK }
    unsafe fn get_one(&self, i: u32, v: *mut f32) -> Hr { let o = match self.stream() { Ok(o) => o, Err(e) => return e }; match o.stream.gains().get(i as usize) { Some(x) => { *v = *x; OK } None => ARGUMENT } }
    unsafe fn set_all(&self, n: u32, v: *const f32) -> Hr { let o = match self.stream() { Ok(o) => o, Err(e) => return e }; if n as usize != o.stream.format.channels as usize || v.is_null() { return ARGUMENT } let g = std::slice::from_raw_parts(v, n as usize); if g.iter().any(|v| !(0.0..=1.0).contains(v)) { return ARGUMENT } o.stream.set_gains(g); OK }
    unsafe fn get_all(&self, n: u32, v: *mut f32) -> Hr { let o = match self.stream() { Ok(o) => o, Err(e) => return e }; if n as usize != o.stream.format.channels as usize || v.is_null() { return ARGUMENT } for (i, g) in o.stream.gains().into_iter().enumerate() { *v.add(i) = g; } OK }
}
face! { EACH for Client: [guid("93014887-242D-4068-8A15-CF5E93B90FE3")] {
    fn GetChannelCount(me, n: *mut u32) -> Hr { *n = open!(me).stream.format.channels as u32; OK }
    fn SetChannelVolume(me, i: u32, v: f32) -> Hr { me.set_one(i, v) }
    fn GetChannelVolume(me, i: u32, v: *mut f32) -> Hr { me.get_one(i, v) }
    fn SetAllVolumes(me, n: u32, v: *const f32) -> Hr { me.set_all(n, v) }
    fn GetAllVolumes(me, n: u32, v: *mut f32) -> Hr { me.get_all(n, v) }
} }
face! { CHANNELS for Client: [guid("1C158861-B533-4B30-B1CF-E853E51C59B8")] {
    fn GetChannelCount(me, n: *mut u32) -> Hr { *n = open!(me).stream.format.channels as u32; OK }
    fn SetChannelVolume(me, i: u32, v: f32, why: *const Guid) -> Hr { me.set_one(i, v) }
    fn GetChannelVolume(me, i: u32, v: *mut f32) -> Hr { me.get_one(i, v) }
    fn SetAllVolumes(me, n: u32, v: *const f32, why: *const Guid) -> Hr { me.set_all(n, v) }
    fn GetAllVolumes(me, n: u32, v: *mut f32) -> Hr { me.get_all(n, v) }
} }

// ---- the program's sound as one thing: what the desktop's list of programs shows
struct Session;
static SAID: Mutex<(Option<String>, String, Guid)> = Mutex::new((None, String::new(), Guid(0, 0, 0, [0; 8])));
static LISTEN: Mutex<Vec<Theirs>> = Mutex::new(Vec::new());
unsafe fn told(f: impl Fn(usize)) { let all: Vec<Theirs> = LISTEN.lock().unwrap().clone(); for t in all { f(t.at()); } }
face! { SIMPLE for Session: [guid("87CE5498-68D6-44E5-9215-6DA47EF883D8")] {
    fn SetMasterVolume(me, v: f32, why: *const Guid) -> Hr { if !(0.0..=1.0).contains(&v) { return ARGUMENT } let Some(s) = pulse::server() else { return NO_DEVICE }; s.set_session(Some(v), None); let m = s.session().1 as i32; told(|t| { ask!(t, 5, (f32, i32, *const Guid) -> Hr, v, m, why); }); OK }
    fn GetMasterVolume(me, v: *mut f32) -> Hr { if v.is_null() { return POINTER } *v = pulse::server().map_or(1.0, |s| s.session().0); OK }
    fn SetMute(me, m: i32, why: *const Guid) -> Hr { let Some(s) = pulse::server() else { return NO_DEVICE }; s.set_session(None, Some(m != 0)); let v = s.session().0; told(|t| { ask!(t, 5, (f32, i32, *const Guid) -> Hr, v, m, why); }); OK }
    fn GetMute(me, m: *mut i32) -> Hr { if m.is_null() { return POINTER } *m = pulse::server().is_some_and(|s| s.session().1) as i32; OK }
} }
face! { CONTROL for Session: [guid("F4B1A599-7266-4319-A8CA-E70ACB11E8CD"), guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D")] {
    fn GetState(me, s: *mut u32) -> Hr { if s.is_null() { return POINTER } *s = pulse::server().is_some_and(|s| s.sounds()) as u32; OK }
    fn GetDisplayName(me, out: *mut usize) -> Hr { *out = keep_text(SAID.lock().unwrap().0.as_deref().unwrap_or("")); OK }
    fn SetDisplayName(me, t: *const u16, why: *const Guid) -> Hr { if t.is_null() { return POINTER } SAID.lock().unwrap().0 = Some(wide(t)); told(|o| { ask!(o, 3, (*const u16, *const Guid) -> Hr, t, why); }); OK }
    fn GetIconPath(me, out: *mut usize) -> Hr { *out = keep_text(&SAID.lock().unwrap().1); OK }
    fn SetIconPath(me, t: *const u16, why: *const Guid) -> Hr { if t.is_null() { return POINTER } SAID.lock().unwrap().1 = wide(t); told(|o| { ask!(o, 4, (*const u16, *const Guid) -> Hr, t, why); }); OK }
    fn GetGroupingParam(me, g: *mut Guid) -> Hr { *g = SAID.lock().unwrap().2; OK }
    fn SetGroupingParam(me, g: *const Guid, why: *const Guid) -> Hr { SAID.lock().unwrap().2 = *g; OK }
    fn RegisterAudioSessionNotification(me, who: usize) -> Hr { let Some(t) = Theirs::keep(who) else { return POINTER }; LISTEN.lock().unwrap().push(t); OK }
    fn UnregisterAudioSessionNotification(me, who: usize) -> Hr { let gone = { let mut l = LISTEN.lock().unwrap(); l.iter().position(|t| t.at() == who).map(|i| l.remove(i)) }; if gone.is_some() { OK } else { NOT_FOUND } }
    fn GetSessionIdentifier(me, out: *mut usize) -> Hr { *out = keep_text(&format!("{}|{}", crate::path::show(&run::about().file), id_of("session"))); OK }
    fn GetSessionInstanceIdentifier(me, out: *mut usize) -> Hr { *out = keep_text(&format!("{}|{}|{}", crate::path::show(&run::about().file), id_of("session"), std::process::id())); OK }
    fn GetProcessId(me, n: *mut u32) -> Hr { *n = std::process::id(); OK }
    fn IsSystemSoundsSession(me) -> Hr { NO }
    fn SetDuckingPreference(me, out: i32) -> Hr { OK }
} }

/// What a program sees of the sound of others is nothing: each has its own slider in the desktop, and only the person moves it.
struct Manager;
face! { MANAGER for Manager: [MANAGERS[0], MANAGERS[1]] {
    fn GetAudioSessionControl(me, g: *const Guid, flags: u32, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = make(Session, [&CONTROL, &SIMPLE]).given(0); OK }
    fn GetSimpleAudioVolume(me, g: *const Guid, flags: u32, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = make(Session, [&CONTROL, &SIMPLE]).given(1); OK }
    fn GetSessionEnumerator(me, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = make(Manager, [&SESSIONS]).given(0); OK }
    fn RegisterSessionNotification(me, who: usize) -> Hr { OK }
    fn UnregisterSessionNotification(me, who: usize) -> Hr { OK }
    fn RegisterDuckNotification(me, id: *const u16, who: usize) -> Hr { OK }
    fn UnregisterDuckNotification(me, who: usize) -> Hr { OK }
} }
face! { SESSIONS for Manager: [guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8")] {
    fn GetCount(me, n: *mut i32) -> Hr { *n = 1; OK }
    fn GetSession(me, i: i32, out: *mut usize) -> Hr { *out = 0; if i != 0 { return ARGUMENT } *out = make(Session, [&CONTROL, &SIMPLE]).given(0); OK }
} }

win! {
    // (avrt: a thread that plays asks to go first. The system's own sound part does that here, and it keeps enough to wait for a busy program)
    fn AvSetMmThreadCharacteristicsW(what: *const u16, n: *mut u32) -> Handle { if !n.is_null() && *n == 0 { *n = 1; } 0x5f0 }
    fn AvSetMmThreadCharacteristicsA(what: *const u8, n: *mut u32) -> Handle { if !n.is_null() && *n == 0 { *n = 1; } 0x5f0 }
    fn AvSetMmThreadPriority(h: Handle, p: i32) -> i32 { 1 }
    fn AvRevertMmThreadCharacteristics(h: Handle) -> i32 { 1 }
}
