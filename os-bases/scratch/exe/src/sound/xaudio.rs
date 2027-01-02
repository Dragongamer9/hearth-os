//! XAudio2 (2.4 to 2.9), its effects and X3DAudio. The mixing itself is FAudio's (zlib license), unchanged, as its own file: FAudio.dll, built for
//! Windows from its source (`others/faudio.sh`) so that it plays through our WASAPI like any program does. Here is what programs see of it: COM's
//! objects, and the differences between the versions. Without that file there's no XAudio2, and a program that asks for it is told so by name.

use std::{collections::HashMap, path::PathBuf, sync::{atomic::{AtomicU32, Ordering::*}, Mutex, OnceLock}};

use super::pulse;
use crate::{com::*, pe::{self, Asked}, run};

fn place() -> Option<PathBuf> {
    if crate::old::on() { return None }
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("share/brackhorn/windows")));
    std::env::var_os("BRACKHORN_DLLS").map(PathBuf::from).into_iter().chain(beside).chain([PathBuf::from("/usr/share/brackhorn/windows")]).map(|d| d.join("FAudio.dll")).find(|f| f.is_file())
}
/// One of FAudio's functions.
fn theirs(name: &str) -> usize {
    static BASE: OnceLock<usize> = OnceLock::new();
    let b = *BASE.get_or_init(|| place().and_then(|p| unsafe { run::later(&p) }.map_err(|e| eprintln!("FAudio.dll: {e}")).ok()).unwrap_or(0));
    if b == 0 { 0 } else { pe::address(b, &Asked::Name(name.into())).unwrap_or(0) }
}
macro_rules! fa {
    ($name:literal, ($($t:ty),*) $(-> $r:ty)?, $($a:expr),*) => {{
        static F: OnceLock<usize> = OnceLock::new();
        let f = *F.get_or_init(|| theirs(concat!("FAudio", $name)));
        if f == 0 { eprintln!(concat!("FAudio.dll has no FAudio", $name)); run::end(120) }
        let f: unsafe extern "win64" fn($($t),*) $(-> $r)? = std::mem::transmute(f);
        f($($a),*)
    }};
}

const INVALID: Hr = bad(0x8896_0001);
const NO_EFFECT: Hr = bad(0x8896_0003);

// ---- effects: the program's for FAudio, and FAudio's for the program
/// An effect as FAudio sees it: fourteen functions, and behind them the program's own object.
#[repr(C)]
struct Fx { f: [usize; 14], o: usize, p: usize, refs: AtomicU32 }
macro_rules! passed { ($($name:ident $n:literal $of:ident ($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => { $( unsafe extern "win64" fn $name(x: *const Fx $(, $a: $t)*) $(-> $r)? { ask!((*x).$of, $n, ($($t),*) $(-> $r)?, $($a),*) } )* } }
passed! {
    fx_about 3 o (a: usize) -> Hr; fx_in 4 o (a: usize, b: usize, c: usize) -> Hr; fx_out 5 o (a: usize, b: usize, c: usize) -> Hr; fx_init 6 o (a: usize, n: u32) -> Hr; fx_reset 7 o ();
    fx_lock 8 o (n: u32, a: usize, m: u32, b: usize) -> Hr; fx_unlock 9 o (); fx_go 10 o (n: u32, a: usize, m: u32, b: usize, on: i32); fx_frames_in 11 o (n: u32) -> u32; fx_frames_out 12 o (n: u32) -> u32;
    fx_set 3 p (a: usize, n: u32); fx_get 4 p (a: usize, n: u32);
}
unsafe extern "win64" fn fx_add(x: *const Fx) -> i32 { (*x).refs.fetch_add(1, SeqCst) as i32 + 1 }
unsafe extern "win64" fn fx_release(x: *const Fx) -> i32 {
    let left = (*x).refs.fetch_sub(1, SeqCst) - 1;
    if left == 0 { for o in [(*x).p, (*x).o] { if o != 0 { ask!(o, 2, () -> u32,); } } drop(Box::from_raw(x as *mut Fx)); }
    left as i32
}
const XAPO: [Guid; 2] = [guid("A410B984-9839-4819-A0BE-2856AE6B3ADB"), guid("A90BC001-E897-E897-55E4-9E4700000000")];
const PARAMETERS: [Guid; 2] = [guid("26D95C66-80F2-499A-AD54-5AE7F01C6D98"), guid("A90BC001-E897-E897-55E4-9E4700000001")];
unsafe fn face_of(o: usize, ids: &[Guid]) -> usize { for i in ids { let mut f = 0usize; if ask!(o, 0, (*const Guid, *mut usize) -> Hr, i, &mut f) >= 0 && f != 0 { return f } } 0 }
/// What FAudio gets for an effect a program hands us. It's ours to let go of again.
unsafe fn effect(o: usize) -> Option<usize> {
    if is_ours(o, &EFFECT) { let x = object::<Effect>(o as *const Face).0; fapo(x, 0, 0, 0, 0); return Some(x) }
    if o == 0 { return None }
    let main = face_of(o, &XAPO);
    if main == 0 { return None }
    let p = face_of(o, &PARAMETERS);
    let f = [fx_add as *const () as usize, fx_release as *const () as usize, fx_about as *const () as usize, fx_in as *const () as usize, fx_out as *const () as usize, fx_init as *const () as usize, fx_reset as *const () as usize, fx_lock as *const () as usize, fx_unlock as *const () as usize, fx_go as *const () as usize, fx_frames_in as *const () as usize, fx_frames_out as *const () as usize, if p != 0 { fx_set as *const () as usize } else { 0 }, if p != 0 { fx_get as *const () as usize } else { 0 }];
    Some(Box::into_raw(Box::new(Fx { f, o: main, p, refs: AtomicU32::new(1) })) as usize)
}
unsafe fn fapo(x: usize, n: usize, a: usize, b: usize, c: usize) -> Hr { let f: extern "win64" fn(usize, usize, usize, usize) -> Hr = std::mem::transmute((*(x as *const [usize; 14]))[n]); f(x, a, b, c) }

struct Effect(usize);
impl Drop for Effect { fn drop(&mut self) { unsafe { fapo(self.0, 1, 0, 0, 0); } } }
macro_rules! own { ($me:expr, $n:literal, ($($t:ty),*) $(-> $r:ty)?, $($a:expr),*) => {{ let f: extern "win64" fn(usize $(, $t)*) $(-> $r)? = std::mem::transmute((*($me.0 as *const [usize; 14]))[$n]); f($me.0 $(, $a)*) }} }
face! { EFFECT for Effect: [XAPO[0], XAPO[1]] {
    fn GetRegistrationProperties(me, a: usize) -> Hr { own!(me, 2, (usize) -> Hr, a) }
    fn IsInputFormatSupported(me, a: usize, b: usize, c: usize) -> Hr { own!(me, 3, (usize, usize, usize) -> Hr, a, b, c) }
    fn IsOutputFormatSupported(me, a: usize, b: usize, c: usize) -> Hr { own!(me, 4, (usize, usize, usize) -> Hr, a, b, c) }
    fn Initialize(me, a: usize, n: u32) -> Hr { own!(me, 5, (usize, u32) -> Hr, a, n) }
    fn Reset(me) { own!(me, 6, (),) }
    fn LockForProcess(me, n: u32, a: usize, m: u32, b: usize) -> Hr { own!(me, 7, (u32, usize, u32, usize) -> Hr, n, a, m, b) }
    fn UnlockForProcess(me) { own!(me, 8, (),) }
    fn Process(me, n: u32, a: usize, m: u32, b: usize, on: i32) { own!(me, 9, (u32, usize, u32, usize, i32), n, a, m, b, on) }
    fn CalcInputFrames(me, n: u32) -> u32 { own!(me, 10, (u32) -> u32, n) }
    fn CalcOutputFrames(me, n: u32) -> u32 { own!(me, 11, (u32) -> u32, n) }
} }
face! { KNOBS for Effect: [PARAMETERS[0], PARAMETERS[1]] {
    fn SetParameters(me, a: usize, n: u32) { own!(me, 12, (usize, u32), a, n) }
    fn GetParameters(me, a: usize, n: u32) { own!(me, 13, (usize, u32), a, n) }
} }
unsafe fn handed(r: Hr, x: usize, iid: *const Guid, out: *mut usize) -> Hr { if r != 0 { return r } if x == 0 { return NO_EFFECT } hand(Effect(x), [&EFFECT, &KNOBS], iid, out) }
unsafe fn reverb(iid: *const Guid, out: *mut usize) -> Hr { let mut x = 0; let r = fa!("CreateReverb", (*mut usize, u32) -> Hr, &mut x, 0); handed(r, x, iid, out) }
unsafe fn meter(iid: *const Guid, out: *mut usize) -> Hr { let mut x = 0; let r = fa!("CreateVolumeMeter", (*mut usize, u32) -> Hr, &mut x, 0); handed(r, x, iid, out) }

/// A list of effects as FAudio wants it, kept while it's handed over.
#[repr(C)]
#[derive(Clone, Copy)]
struct Link(usize, i32, u32);
struct Chain { all: Vec<Link>, head: [u8; 12] }
impl Chain {
    unsafe fn of(p: *const u8) -> Result<Option<Box<Chain>>, Hr> {
        if p.is_null() { return Ok(None) }
        let (n, at) = ((p as *const u32).read_unaligned() as usize, (p.add(4) as *const usize).read_unaligned());
        if n > 64 || n > 0 && at == 0 { return Err(INVALID) }
        let mut c = Box::new(Chain { all: Vec::with_capacity(n), head: [0; 12] });
        for i in 0..n { let Link(o, on, ch) = ((at + i * 16) as *const Link).read_unaligned(); let Some(x) = effect(o) else { return Err(NO_EFFECT) }; c.all.push(Link(x, on, ch)); }
        c.head[..4].copy_from_slice(&(n as u32).to_le_bytes());
        c.head[4..].copy_from_slice(&(c.all.as_ptr() as usize).to_le_bytes());
        Ok(Some(c))
    }
    fn at(c: &Option<Box<Chain>>) -> usize { c.as_ref().map_or(0, |c| c.head.as_ptr() as usize) }
}
// (FAudio holds on to what it uses by itself)
impl Drop for Chain { fn drop(&mut self) { for x in &self.all { unsafe { fapo(x.0, 1, 0, 0, 0); } } } }

/// Where a voice sends its sound, as FAudio wants it: the same list with its own voices in it.
struct Sends { _all: Vec<u8>, head: [u8; 12] }
impl Sends {
    unsafe fn of(p: *const u8) -> Option<Box<Sends>> {
        if p.is_null() { return None }
        let (n, at) = ((p as *const u32).read_unaligned() as usize, (p.add(4) as *const usize).read_unaligned());
        let mut all = Vec::with_capacity(n * 12);
        for i in 0..n { let (flags, v) = (((at + i * 12) as *const u32).read_unaligned(), ((at + i * 12 + 4) as *const usize).read_unaligned()); all.extend(flags.to_le_bytes()); all.extend(voice(v).to_le_bytes()); }
        let mut head = [0; 12];
        head[..4].copy_from_slice(&(n as u32).to_le_bytes());
        head[4..].copy_from_slice(&(all.as_ptr() as usize).to_le_bytes());
        Some(Box::new(Sends { _all: all, head }))
    }
    fn at(s: &Option<Box<Sends>>) -> usize { s.as_ref().map_or(0, |s| s.head.as_ptr() as usize) }
}

// ---- what FAudio tells, for the program's own objects (the functions are in another order there)
#[repr(C)]
struct Heard { f: [usize; 7], to: usize }
unsafe extern "win64" fn buffer_end(h: *const Heard, c: usize) { ask!((*h).to, 4, (usize), c) }
unsafe extern "win64" fn buffer_start(h: *const Heard, c: usize) { ask!((*h).to, 3, (usize), c) }
unsafe extern "win64" fn loop_end(h: *const Heard, c: usize) { ask!((*h).to, 5, (usize), c) }
unsafe extern "win64" fn stream_end(h: *const Heard) { ask!((*h).to, 2, (),) }
unsafe extern "win64" fn voice_error(h: *const Heard, c: usize, e: Hr) { ask!((*h).to, 6, (usize, Hr), c, e) }
unsafe extern "win64" fn pass_end(h: *const Heard) { ask!((*h).to, 1, (),) }
unsafe extern "win64" fn voice_pass(h: *const Heard, n: u32) { ask!((*h).to, 0, (u32), n) }
unsafe extern "win64" fn engine_pass(h: *const Heard) { ask!((*h).to, 0, (),) }
unsafe extern "win64" fn engine_error(h: *const Heard, e: Hr) { ask!((*h).to, 2, (Hr), e) }

// ---- voices
struct Voice { v: usize, old: bool, _heard: Option<Box<Heard>> }
unsafe fn voice(p: usize) -> usize { if p == 0 { 0 } else { object::<Voice>(p as *const Face).v } }

macro_rules! voice_face {
    ($name:ident { $($more:tt)* }) => {
        face! { bare $name for Voice: [] {
            fn GetVoiceDetails(me, d: *mut u32) { let mut b = [0u32; 4]; fa!("Voice_GetVoiceDetails", (usize, *mut u32), me.v, b.as_mut_ptr()); if me.old { for (i, x) in [b[0], b[2], b[3]].into_iter().enumerate() { d.add(i).write_unaligned(x); } } else { for (i, x) in b.into_iter().enumerate() { d.add(i).write_unaligned(x); } } }
            fn SetOutputVoices(me, s: *const u8) -> Hr { let s = Sends::of(s); fa!("Voice_SetOutputVoices", (usize, usize) -> Hr, me.v, Sends::at(&s)) }
            fn SetEffectChain(me, c: *const u8) -> Hr { let c = match Chain::of(c) { Ok(c) => c, Err(e) => return e }; fa!("Voice_SetEffectChain", (usize, usize) -> Hr, me.v, Chain::at(&c)) }
            fn EnableEffect(me, i: u32, set: u32) -> Hr { fa!("Voice_EnableEffect", (usize, u32, u32) -> Hr, me.v, i, set) }
            fn DisableEffect(me, i: u32, set: u32) -> Hr { fa!("Voice_DisableEffect", (usize, u32, u32) -> Hr, me.v, i, set) }
            fn GetEffectState(me, i: u32, on: *mut i32) { fa!("Voice_GetEffectState", (usize, u32, *mut i32), me.v, i, on) }
            fn SetEffectParameters(me, i: u32, p: usize, n: u32, set: u32) -> Hr { fa!("Voice_SetEffectParameters", (usize, u32, usize, u32, u32) -> Hr, me.v, i, p, n, set) }
            fn GetEffectParameters(me, i: u32, p: usize, n: u32) -> Hr { fa!("Voice_GetEffectParameters", (usize, u32, usize, u32) -> Hr, me.v, i, p, n) }
            fn SetFilterParameters(me, p: usize, set: u32) -> Hr { fa!("Voice_SetFilterParameters", (usize, usize, u32) -> Hr, me.v, p, set) }
            fn GetFilterParameters(me, p: usize) { fa!("Voice_GetFilterParameters", (usize, usize), me.v, p) }
            fn SetOutputFilterParameters(me, to: usize, p: usize, set: u32) -> Hr { fa!("Voice_SetOutputFilterParameters", (usize, usize, usize, u32) -> Hr, me.v, voice(to), p, set) }
            fn GetOutputFilterParameters(me, to: usize, p: usize) { fa!("Voice_GetOutputFilterParameters", (usize, usize, usize), me.v, voice(to), p) }
            fn SetVolume(me, v: f32, set: u32) -> Hr { fa!("Voice_SetVolume", (usize, f32, u32) -> Hr, me.v, v, set) }
            fn GetVolume(me, v: *mut f32) { fa!("Voice_GetVolume", (usize, *mut f32), me.v, v) }
            fn SetChannelVolumes(me, n: u32, v: usize, set: u32) -> Hr { fa!("Voice_SetChannelVolumes", (usize, u32, usize, u32) -> Hr, me.v, n, v, set) }
            fn GetChannelVolumes(me, n: u32, v: usize) { fa!("Voice_GetChannelVolumes", (usize, u32, usize), me.v, n, v) }
            fn SetOutputMatrix(me, to: usize, a: u32, b: u32, m: usize, set: u32) -> Hr { fa!("Voice_SetOutputMatrix", (usize, usize, u32, u32, usize, u32) -> Hr, me.v, voice(to), a, b, m, set) }
            fn GetOutputMatrix(me, to: usize, a: u32, b: u32, m: usize) { fa!("Voice_GetOutputMatrix", (usize, usize, u32, u32, usize), me.v, voice(to), a, b, m) }
            fn DestroyVoice(me) { fa!("Voice_DestroyVoice", (usize), me.v); release(me.at(0) as *const Face); }
            $($more)*
        } }
    };
}
voice_face! { SUBMIX { } }
voice_face! { MASTER {
    fn GetChannelMask(me, m: *mut u32) -> Hr { fa!("MasteringVoice_GetChannelMask", (usize, *mut u32) -> Hr, me.v, m) }
} }
voice_face! { SOURCE {
    fn Start(me, flags: u32, set: u32) -> Hr { fa!("SourceVoice_Start", (usize, u32, u32) -> Hr, me.v, flags, set) }
    fn Stop(me, flags: u32, set: u32) -> Hr { fa!("SourceVoice_Stop", (usize, u32, u32) -> Hr, me.v, flags, set) }
    fn SubmitSourceBuffer(me, b: usize, w: usize) -> Hr { fa!("SourceVoice_SubmitSourceBuffer", (usize, usize, usize) -> Hr, me.v, b, w) }
    fn FlushSourceBuffers(me) -> Hr { fa!("SourceVoice_FlushSourceBuffers", (usize) -> Hr, me.v) }
    fn Discontinuity(me) -> Hr { fa!("SourceVoice_Discontinuity", (usize) -> Hr, me.v) }
    fn ExitLoop(me, set: u32) -> Hr { fa!("SourceVoice_ExitLoop", (usize, u32) -> Hr, me.v, set) }
    fn GetState(me, s: usize, flags: u32) { fa!("SourceVoice_GetState", (usize, usize, u32), me.v, s, if me.old { 0 } else { flags }) }
    fn SetFrequencyRatio(me, r: f32, set: u32) -> Hr { fa!("SourceVoice_SetFrequencyRatio", (usize, f32, u32) -> Hr, me.v, r, set) }
    fn GetFrequencyRatio(me, r: *mut f32) { fa!("SourceVoice_GetFrequencyRatio", (usize, *mut f32), me.v, r) }
    fn SetSourceSampleRate(me, r: u32) -> Hr { fa!("SourceVoice_SetSourceSampleRate", (usize, u32) -> Hr, me.v, r) }
} }

// ---- the engine
struct Audio { f: usize, old: bool, heard: Mutex<HashMap<usize, Box<Heard>>> }
impl Drop for Audio { fn drop(&mut self) { unsafe { fa!("_Release", (usize) -> u32, self.f); } } }

macro_rules! audio_face {
    ($name:ident [$($id:expr),*] { $($first:tt)* } { $($master:tt)* }) => {
        face! { $name for Audio: [$($id),*] {
            $($first)*
            fn RegisterForCallbacks(me, to: usize) -> Hr {
                if to == 0 { return INVALID }
                let mut all = me.heard.lock().unwrap();
                if all.contains_key(&to) { return OK }
                let h = Box::new(Heard { f: [engine_error as *const () as usize, pass_end as *const () as usize, engine_pass as *const () as usize, 0, 0, 0, 0], to });
                let r = fa!("_RegisterForCallbacks", (usize, usize) -> Hr, me.f, &*h as *const Heard as usize);
                all.insert(to, h);
                r
            }
            fn UnregisterForCallbacks(me, to: usize) { let h = me.heard.lock().unwrap().remove(&to); if let Some(h) = h { fa!("_UnregisterForCallbacks", (usize, usize), me.f, &*h as *const Heard as usize) } }
            fn CreateSourceVoice(me, out: *mut usize, format: usize, flags: u32, most: f32, to: usize, sends: *const u8, chain: *const u8) -> Hr {
                if out.is_null() { return INVALID }
                *out = 0;
                let (s, c) = (Sends::of(sends), match Chain::of(chain) { Ok(c) => c, Err(e) => return e });
                let h = (to != 0).then(|| Box::new(Heard { f: [buffer_end as *const () as usize, buffer_start as *const () as usize, loop_end as *const () as usize, stream_end as *const () as usize, voice_error as *const () as usize, pass_end as *const () as usize, voice_pass as *const () as usize], to }));
                let mut v = 0usize;
                let r = fa!("_CreateSourceVoice", (usize, *mut usize, usize, u32, f32, usize, usize, usize) -> Hr, me.f, &mut v, format, flags, most, h.as_ref().map_or(0, |h| &**h as *const Heard as usize), Sends::at(&s), Chain::at(&c));
                if r == OK { *out = make(Voice { v, old: me.old, _heard: h }, [&SOURCE]).given(0); }
                r
            }
            fn CreateSubmixVoice(me, out: *mut usize, n: u32, rate: u32, flags: u32, stage: u32, sends: *const u8, chain: *const u8) -> Hr {
                if out.is_null() { return INVALID }
                *out = 0;
                let (s, c) = (Sends::of(sends), match Chain::of(chain) { Ok(c) => c, Err(e) => return e });
                let mut v = 0usize;
                let r = fa!("_CreateSubmixVoice", (usize, *mut usize, u32, u32, u32, u32, usize, usize) -> Hr, me.f, &mut v, n, rate, flags, stage, Sends::at(&s), Chain::at(&c));
                if r == OK { *out = make(Voice { v, old: me.old, _heard: None }, [&SUBMIX]).given(0); }
                r
            }
            $($master)*
            fn StartEngine(me) -> Hr { fa!("_StartEngine", (usize) -> Hr, me.f) }
            fn StopEngine(me) { fa!("_StopEngine", (usize), me.f) }
            fn CommitChanges(me, set: u32) -> Hr { fa!("_CommitOperationSet", (usize, u32) -> Hr, me.f, set) }
            fn GetPerformanceData(me, p: usize) { fa!("_GetPerformanceData", (usize, usize), me.f, p) }
            fn SetDebugConfiguration(me, p: usize, x: usize) { fa!("_SetDebugConfiguration", (usize, usize, usize), me.f, p, x) }
        } }
    };
}
impl Audio {
    unsafe fn master(&self, out: *mut usize, n: u32, rate: u32, flags: u32, device: u32, chain: *const u8) -> Hr {
        if out.is_null() { return INVALID }
        *out = 0;
        // (FAudio counts on there being one)
        if pulse::server().is_none_or(|s| s.devices().usual(false).is_none()) { return NOT_FOUND }
        let c = match Chain::of(chain) { Ok(c) => c, Err(e) => return e };
        let mut v = 0usize;
        let r = fa!("_CreateMasteringVoice", (usize, *mut usize, u32, u32, u32, u32, usize) -> Hr, self.f, &mut v, n, rate, flags, device, Chain::at(&c));
        if r == OK { *out = make(Voice { v, old: self.old, _heard: None }, [&MASTER]).given(0); }
        r
    }
}
audio_face! { AUDIO7 [guid("8BCF1F58-9FE7-4583-8AC6-E2ADC465C8BB")] {
    fn GetDeviceCount(me, n: *mut u32) -> Hr { fa!("_GetDeviceCount", (usize, *mut u32) -> Hr, me.f, n) }
    fn GetDeviceDetails(me, i: u32, d: usize) -> Hr { fa!("_GetDeviceDetails", (usize, u32, usize) -> Hr, me.f, i, d) }
    fn Initialize(me, flags: u32, on: u32) -> Hr { fa!("_Initialize", (usize, u32, u32) -> Hr, me.f, flags, on) }
} {
    fn CreateMasteringVoice(me, out: *mut usize, n: u32, rate: u32, flags: u32, device: u32, chain: *const u8) -> Hr { me.master(out, n, rate, flags, device, chain) }
} }
audio_face! { AUDIO8 [guid("60D8DAC8-5AA1-4E8E-B597-2F5E2883D484"), guid("2B02E3CF-2E0B-4EC3-BE45-1B2A3FE7210D")] { } {
    fn CreateMasteringVoice(me, out: *mut usize, n: u32, rate: u32, flags: u32, device: *const u16, chain: *const u8, kind: u32) -> Hr {
        // FAudio counts the devices, the usual one first. (by its id, or by the id Windows' own list of devices gives: that one ends with it)
        let t = crate::win::wide(device).to_lowercase();
        let i = if t.is_empty() { Some(0) } else { pulse::server().and_then(|s| { let d = s.devices(); let all: Vec<_> = d.all.iter().filter(|d| !d.record).collect(); let usual = all.iter().position(|x| d.usual(false).is_some_and(|u| u.name == x.name)).unwrap_or(0); let i = all.iter().position(|x| t.contains(&super::id_of(&x.name).to_string().to_lowercase()))?; Some(if i == usual { 0 } else if i == 0 { usual } else { i }) }) };
        match i { Some(i) => me.master(out, n, rate, flags, i as u32, chain), None => { if !out.is_null() { *out = 0; } NOT_FOUND } }
    }
} }

unsafe fn engine(version: u8, begin: Option<(u32, u32)>) -> Result<Audio, Hr> {
    let mut f = 0usize;
    let r = fa!("COMConstructEXT", (*mut usize, u8) -> Hr, &mut f, version);
    if r != OK { return Err(r) }
    let a = Audio { f, old: version < 8, heard: Mutex::default() };
    if let Some((flags, on)) = begin { let r = fa!("_Initialize", (usize, u32, u32) -> Hr, f, flags, on); if r != OK { return Err(r) } }
    Ok(a)
}
unsafe fn old_engine(iid: *const Guid, out: *mut usize) -> Hr { match engine(7, None) { Ok(a) => hand(a, [&AUDIO7], iid, out), Err(e) => e } }

pub fn class(c: &Guid) -> Option<Maker> {
    // (2.4 to 2.7, each with its debugging twin: they have the same functions)
    const ENGINE: [Guid; 8] = [guid("5A508685-A254-4FBA-9B82-9A24B00306AF"), guid("DB05EA35-0329-4D4B-A53A-6DEAD03D3852"), guid("3EDA9B49-2085-498B-9BB2-39A6778493DE"), guid("47199894-7CC2-444D-9873-CED2562CC60E"), guid("4C9B6DDE-6809-46E6-A278-9B6A97588670"), guid("715BDD1A-AA82-436B-B0FA-6ACEA39BD0A1"), guid("03219E78-5BC3-44D1-B92E-F63D89CC6526"), guid("4256535C-1EA4-4D4B-8AD5-F9DB762ECA9E")];
    const METER: [Guid; 4] = [guid("CAC1105F-619B-4D04-831A-44E1CBF12D57"), guid("E48C5A3F-93EF-43BB-A092-2C7CEB946F27"), guid("2139E6DA-C341-4774-9AC3-B4E026347F64"), guid("C7338B95-52B8-4542-AA79-42EB016C8C1C")];
    const REVERB: [Guid; 4] = [guid("6A93130E-1D53-41D1-A9CF-E758800BB179"), guid("CECEC95A-D894-491A-BEE3-5E106FB59F2D"), guid("D06DF0D0-8518-441E-822F-5451D5C595B8"), guid("8BB7778B-645B-4475-9A73-1DE3170BD3AF")];
    let m: Maker = if ENGINE.contains(c) { old_engine } else if METER.contains(c) { meter } else if REVERB.contains(c) { reverb } else { return None };
    place().map(|_| m)
}

mod ways {
    use super::*;
    win! {
        fn XAudio2Create(out: *mut usize, flags: u32, on: u32) -> Hr { if out.is_null() { return INVALID } *out = 0; match engine(8, Some((flags, on))) { Ok(a) => { *out = make(a, [&AUDIO8]).given(0); OK } Err(e) => e } }
        fn XAudio2CreateWithVersionInfo(out: *mut usize, flags: u32, on: u32, version: u32) -> Hr { XAudio2Create(out, flags, on) }
        fn CreateAudioReverb(out: *mut usize) -> Hr { reverb(&IUNKNOWN, out) }
        fn CreateAudioVolumeMeter(out: *mut usize) -> Hr { meter(&IUNKNOWN, out) }
        fn CreateFX(class: *const Guid, out: *mut usize, with: usize, n: u32) -> Hr {
            static F: OnceLock<usize> = OnceLock::new();
            let f = *F.get_or_init(|| theirs("FAPOFX_CreateFX"));
            if f == 0 { return NO_EFFECT }
            let f: unsafe extern "win64" fn(*const Guid, *mut usize, usize, u32) -> Hr = std::mem::transmute(f);
            let mut x = 0;
            let r = f(class, &mut x, with, n);
            handed(r, x, &IUNKNOWN, out)
        }
        fn X3DAudioInitialize(mask: u32, speed: f32, h: usize) -> Hr {
            static F: OnceLock<usize> = OnceLock::new();
            let f = *F.get_or_init(|| theirs("F3DAudioInitialize8"));
            if f == 0 { return FAIL }
            let f: unsafe extern "win64" fn(u32, f32, usize) -> Hr = std::mem::transmute(f);
            f(mask, speed, h)
        }
        fn X3DAudioCalculate(h: usize, ear: usize, from: usize, flags: u32, out: usize) {
            static F: OnceLock<usize> = OnceLock::new();
            let f = *F.get_or_init(|| theirs("F3DAudioCalculate"));
            if f == 0 { return }
            let f: unsafe extern "win64" fn(usize, usize, usize, u32, usize) = std::mem::transmute(f);
            f(h, ear, from, flags, out)
        }
    }
}
pub fn find(name: &str) -> Option<usize> { ways::find(name).filter(|_| place().is_some()) }
