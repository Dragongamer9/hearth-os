//! XAudio2 (2.7 to 2.9), its effects and X3DAudio. The mixing itself is FAudio's (zlib license), unchanged, as its own file: FAudio.dll, built for
//! Windows from its source (`others/faudio.sh`) so that it plays through our WASAPI like any program does
//! (FAudio32.dll for 32 bit programs). Here is what programs see of it: COM's
//! objects, and the differences between the versions. Without that file there's no XAudio2, and a program that asks for it is told so by name.

use std::{collections::HashMap, path::PathBuf, sync::{atomic::{AtomicU32, Ordering::*}, Mutex, OnceLock}};

use super::pulse;
use crate::{com::*, facts::{self, at}, old, pe::{self, Asked}, run, win::Sig};

fn place() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("share/brackhorn/windows")));
    std::env::var_os("BRACKHORN_DLLS").map(PathBuf::from).into_iter().chain(beside).chain([PathBuf::from("/usr/share/brackhorn/windows")]).map(|d| d.join(if old::on() { "FAudio32.dll" } else { "FAudio.dll" })).find(|f| f.is_file())
}
/// One of FAudio's functions.
fn theirs(name: &str) -> usize {
    static BASE: OnceLock<usize> = OnceLock::new();
    let b = *BASE.get_or_init(|| place().and_then(|p| unsafe { run::later(&p) }.map_err(|e| eprintln!("FAudio.dll: {e}")).ok()).unwrap_or(0));
    if b == 0 { 0 } else { pe::address(b, &Asked::Name(name.into())).map_or(0, old::back) }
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

use facts::{XAUDIO2_E_INVALID_CALL as INVALID, XAUDIO2_E_XAPO_CREATION_FAILED as NO_EFFECT};

/// What Microsoft's lists of today don't have: IXAudio2, IXAPO and IXAPOParameters of 2.7. From SharpDX (MIT), and so is that 2.7 has three functions more in front.
pub const OLD: &[Guid] = &[guid("8BCF1F58-9FE7-4583-8AC6-E2ADC465C8BB"), guid("A90BC001-E897-E897-55E4-9E4700000000"), guid("A90BC001-E897-E897-55E4-9E4700000001")];
#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static Table)> { vec![(&[], &EFFECT), (&[], &KNOBS), (&["IXAudio2SubmixVoice"], &SUBMIX), (&["IXAudio2MasteringVoice"], &MASTER), (&["IXAudio2SourceVoice"], &SOURCE), (&[], &AUDIO8)] }

// ---- effects: the program's for FAudio, and FAudio's for the program
// An effect as FAudio sees it: fourteen functions, and behind them the program's own object, where its knobs are, and how many hold it.
const MAIN: usize = 14;
const KNOB: usize = 15;
const HELD: usize = 16;
unsafe fn part(x: usize, n: usize) -> usize { word(x + n * long()) }
/// Functions of ours that FAudio calls: where each is for it, and what it takes.
macro_rules! passed {
    ($all:ident: $($name:ident($x:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $b:block)*) => {
        $( unsafe extern "win64" fn $name($x: usize $(, $a: $t)*) $(-> $r)? $b )*
        fn $all() -> usize {
            static LOW: OnceLock<usize> = OnceLock::new();
            *LOW.get_or_init(|| {
                let all = [$(Sig { at: $name as *const () as usize, takes: &[("usize", 8) $(, (stringify!($t), size_of::<$t>()))*], gives: &[$((stringify!($r), size_of::<$r>()))?] }),*];
                if old::on() { old::table(&all, false) } else { Box::leak(Box::new(all.map(|s| s.at))).as_ptr() as usize }
            })
        }
    };
}
passed! { effect_calls:
    fx_add(x) -> i32 { (*((x + HELD * long()) as *const AtomicU32)).fetch_add(1, SeqCst) as i32 + 1 }
    fx_release(x) -> i32 { let left = (*((x + HELD * long()) as *const AtomicU32)).fetch_sub(1, SeqCst) - 1; if left == 0 { for o in [part(x, KNOB), part(x, MAIN)] { if o != 0 { ask!(o, 2, () -> u32,); } } libc::free(x as _); } left as i32 }
    fx_about(x, a: usize) -> Hr { ask!(part(x, MAIN), at::IXAPO_GetRegistrationProperties, (usize) -> Hr, a) }
    fx_in(x, a: usize, b: usize, c: usize) -> Hr { ask!(part(x, MAIN), at::IXAPO_IsInputFormatSupported, (usize, usize, usize) -> Hr, a, b, c) }
    fx_out(x, a: usize, b: usize, c: usize) -> Hr { ask!(part(x, MAIN), at::IXAPO_IsOutputFormatSupported, (usize, usize, usize) -> Hr, a, b, c) }
    fx_init(x, a: usize, n: u32) -> Hr { ask!(part(x, MAIN), at::IXAPO_Initialize, (usize, u32) -> Hr, a, n) }
    fx_reset(x) { ask!(part(x, MAIN), at::IXAPO_Reset, (),) }
    fx_lock(x, n: u32, a: usize, m: u32, b: usize) -> Hr { ask!(part(x, MAIN), at::IXAPO_LockForProcess, (u32, usize, u32, usize) -> Hr, n, a, m, b) }
    fx_unlock(x) { ask!(part(x, MAIN), at::IXAPO_UnlockForProcess, (),) }
    fx_go(x, n: u32, a: usize, m: u32, b: usize, on: i32) { ask!(part(x, MAIN), at::IXAPO_Process, (u32, usize, u32, usize, i32), n, a, m, b, on) }
    fx_frames_in(x, n: u32) -> u32 { ask!(part(x, MAIN), at::IXAPO_CalcInputFrames, (u32) -> u32, n) }
    fx_frames_out(x, n: u32) -> u32 { ask!(part(x, MAIN), at::IXAPO_CalcOutputFrames, (u32) -> u32, n) }
    fx_set(x, a: usize, n: u32) { ask!(part(x, KNOB), at::IXAPOParameters_SetParameters, (usize, u32), a, n) }
    fx_get(x, a: usize, n: u32) { ask!(part(x, KNOB), at::IXAPOParameters_GetParameters, (usize, u32), a, n) }
}
const XAPO: [Guid; 2] = [facts::IID_IXAPO, OLD[1]];
const PARAMETERS: [Guid; 2] = [facts::IID_IXAPOParameters, OLD[2]];
unsafe fn face_of(o: usize, ids: &[Guid]) -> usize { for i in ids { let (i, mut f) = (*i, 0usize); if ask!(o, 0, (*const Guid, *mut usize) -> Hr, &i, &mut f) >= 0 && f != 0 { return f } } 0 }
/// What FAudio gets for an effect a program hands us. It's ours to let go of again.
unsafe fn effect(o: usize) -> Option<usize> {
    if is_ours(o, &EFFECT) { let x = object::<Effect>(o as *const Face).0; fapo(x, 0, 0, 0, 0); return Some(x) }
    if o == 0 { return None }
    let main = face_of(o, &XAPO);
    if main == 0 { return None }
    let p = face_of(o, &PARAMETERS);
    let x = Low::room(17 * long());
    let (at, f) = (x.at(), effect_calls());
    // (one without knobs has none for FAudio either)
    for i in 0..if p != 0 { 14 } else { 12 } { set_word(at + i * long(), part(f, i)); }
    set_word(at + MAIN * long(), main);
    set_word(at + KNOB * long(), p);
    *((at + HELD * long()) as *mut u32) = 1;
    std::mem::forget(x);
    Some(at)
}
unsafe fn fapo(x: usize, n: usize, a: usize, b: usize, c: usize) -> Hr { let f: extern "win64" fn(usize, usize, usize, usize) -> Hr = std::mem::transmute(old::back(part(x, n))); f(x, a, b, c) }

struct Effect(usize);
impl Drop for Effect { fn drop(&mut self) { unsafe { fapo(self.0, 1, 0, 0, 0); } } }
macro_rules! own { ($me:expr, $n:literal, ($($t:ty),*) $(-> $r:ty)?, $($a:expr),*) => {{ let f: extern "win64" fn(usize $(, $t)*) $(-> $r)? = std::mem::transmute(old::back(part($me.0, $n))); f($me.0 $(, $a)*) }} }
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

/// A number of 4 bytes and an address, one right after the other: how XAudio2 writes down every list (and FAudio too).
unsafe fn counted(p: usize) -> (usize, usize) { ((p as *const u32).read_unaligned() as usize, far(p + 4)) }
unsafe fn far(at: usize) -> usize { if old::on() { word(at) } else { (at as *const usize).read_unaligned() } }
fn put_far(b: &mut Vec<u8>, v: usize) { b.extend(&v.to_le_bytes()[..long()]); }
struct Given { head: Low, _all: Low }
fn given(n: usize, all: &[u8]) -> Given { let all = Low::bytes(all); let mut h = (n as u32).to_le_bytes().to_vec(); put_far(&mut h, all.at()); Given { head: Low::bytes(&h), _all: all } }
fn place_of(g: &Option<Given>) -> usize { g.as_ref().map_or(0, |g| g.head.at()) }

/// A list of effects as FAudio wants it, kept while it's handed over. (FAudio holds on to what it uses by itself)
struct Chain { mine: Vec<usize>, list: Option<Given> }
impl Chain {
    unsafe fn of(p: *const u8) -> Result<Chain, Hr> {
        let mut c = Chain { mine: Vec::new(), list: None };
        if p.is_null() { return Ok(c) }
        let (n, at) = counted(p as usize);
        if n > 64 || n > 0 && at == 0 { return Err(INVALID) }
        let (mut all, each) = (Vec::new(), long() + 8);
        for i in 0..n {
            let e = at + i * each;
            let Some(x) = effect(far(e)) else { return Err(NO_EFFECT) };
            c.mine.push(x);
            put_far(&mut all, x);
            all.extend((((e + long()) as *const [u8; 8])).read());
        }
        c.list = Some(given(n, &all));
        Ok(c)
    }
    fn at(c: &Chain) -> usize { place_of(&c.list) }
}
impl Drop for Chain { fn drop(&mut self) { for x in &self.mine { unsafe { fapo(*x, 1, 0, 0, 0); } } } }

/// Where a voice sends its sound, as FAudio wants it: the same list with its own voices in it.
unsafe fn sends(p: *const u8) -> Option<Given> {
    if p.is_null() { return None }
    let (n, at) = counted(p as usize);
    let mut all = Vec::new();
    for i in 0..n { let (flags, v) = counted(at + i * (4 + long())); all.extend((flags as u32).to_le_bytes()); put_far(&mut all, voice(v)); }
    Some(given(n, &all))
}

// ---- what FAudio tells, for the program's own objects (the functions are in another order there; behind them is the object)
unsafe fn to(h: usize) -> usize { part(h, 7) }
passed! { voice_calls:
    buffer_end(h, c: usize) { ask!(to(h), at::IXAudio2VoiceCallback_OnBufferEnd, (usize), c) }
    buffer_start(h, c: usize) { ask!(to(h), at::IXAudio2VoiceCallback_OnBufferStart, (usize), c) }
    loop_end(h, c: usize) { ask!(to(h), at::IXAudio2VoiceCallback_OnLoopEnd, (usize), c) }
    stream_end(h) { ask!(to(h), at::IXAudio2VoiceCallback_OnStreamEnd, (),) }
    voice_error(h, c: usize, e: Hr) { ask!(to(h), at::IXAudio2VoiceCallback_OnVoiceError, (usize, Hr), c, e) }
    pass_end(h) { ask!(to(h), at::IXAudio2VoiceCallback_OnVoiceProcessingPassEnd, (),) }
    voice_pass(h, n: u32) { ask!(to(h), at::IXAudio2VoiceCallback_OnVoiceProcessingPassStart, (u32), n) }
}
passed! { engine_calls:
    engine_error(h, e: Hr) { ask!(to(h), at::IXAudio2EngineCallback_OnCriticalError, (Hr), e) }
    engine_pass_end(h) { ask!(to(h), at::IXAudio2EngineCallback_OnProcessingPassEnd, (),) }
    engine_pass(h) { ask!(to(h), at::IXAudio2EngineCallback_OnProcessingPassStart, (),) }
}
unsafe fn heard(calls: usize, n: usize, object: usize) -> Low { let mut v: Vec<usize> = (0..n).map(|i| part(calls, i)).collect(); v.resize(7, 0); v.push(object); Low::words(&v) }

// ---- voices
struct Voice { v: usize, old: bool, _heard: Option<Low> }
unsafe fn voice(p: usize) -> usize { if p == 0 { 0 } else { object::<Voice>(p as *const Face).v } }

macro_rules! voice_face {
    ($name:ident { $($more:tt)* }) => {
        face! { bare $name for Voice: [] {
            fn GetVoiceDetails(me, d: *mut u32) { let mut b = [0u32; 4]; fa!("Voice_GetVoiceDetails", (usize, *mut u32), me.v, b.as_mut_ptr()); if me.old { for (i, x) in [b[0], b[2], b[3]].into_iter().enumerate() { d.add(i).write_unaligned(x); } } else { for (i, x) in b.into_iter().enumerate() { d.add(i).write_unaligned(x); } } }
            fn SetOutputVoices(me, s: *const u8) -> Hr { let s = sends(s); fa!("Voice_SetOutputVoices", (usize, usize) -> Hr, me.v, place_of(&s)) }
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
            fn SetVolume(me, v: f32, set: u32) -> Hr { if old::on() { fa!("Voice_SetVolume", (usize, u32, u32) -> Hr, me.v, v.to_bits(), set) } else { fa!("Voice_SetVolume", (usize, f32, u32) -> Hr, me.v, v, set) } }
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
    fn SetFrequencyRatio(me, r: f32, set: u32) -> Hr { if old::on() { fa!("SourceVoice_SetFrequencyRatio", (usize, u32, u32) -> Hr, me.v, r.to_bits(), set) } else { fa!("SourceVoice_SetFrequencyRatio", (usize, f32, u32) -> Hr, me.v, r, set) } }
    fn GetFrequencyRatio(me, r: *mut f32) { fa!("SourceVoice_GetFrequencyRatio", (usize, *mut f32), me.v, r) }
    fn SetSourceSampleRate(me, r: u32) -> Hr { fa!("SourceVoice_SetSourceSampleRate", (usize, u32) -> Hr, me.v, r) }
} }

// ---- the engine
struct Audio { f: usize, old: bool, heard: Mutex<HashMap<usize, Low>> }
impl Drop for Audio { fn drop(&mut self) { unsafe { fa!("_Release", (usize) -> u32, self.f); } } }

macro_rules! audio_face {
    ($name:ident [$($id:expr),*] { $($first:tt)* } { $($master:tt)* }) => {
        face! { $name for Audio: [$($id),*] {
            $($first)*
            fn RegisterForCallbacks(me, to: usize) -> Hr {
                if to == 0 { return INVALID }
                let mut all = me.heard.lock().unwrap();
                if all.contains_key(&to) { return OK }
                let h = heard(engine_calls(), 3, to);
                let r = fa!("_RegisterForCallbacks", (usize, usize) -> Hr, me.f, h.at());
                all.insert(to, h);
                r
            }
            fn UnregisterForCallbacks(me, to: usize) { let h = me.heard.lock().unwrap().remove(&to); if let Some(h) = h { fa!("_UnregisterForCallbacks", (usize, usize), me.f, h.at()) } }
            fn CreateSourceVoice(me, out: *mut usize, format: usize, flags: u32, most: f32, to: usize, sends: *const u8, chain: *const u8) -> Hr {
                if out.is_null() { return INVALID }
                *out = 0;
                let (s, c) = (self::sends(sends), match Chain::of(chain) { Ok(c) => c, Err(e) => return e });
                let h = (to != 0).then(|| heard(voice_calls(), 7, to));
                let mut v = 0usize;
                let (told, sent, chained) = (h.as_ref().map_or(0, Low::at), place_of(&s), Chain::at(&c));
                // (numbers with a point go into 32 bit code as their bits)
                let r = if old::on() { fa!("_CreateSourceVoice", (usize, *mut usize, usize, u32, u32, usize, usize, usize) -> Hr, me.f, &mut v, format, flags, most.to_bits(), told, sent, chained) } else { fa!("_CreateSourceVoice", (usize, *mut usize, usize, u32, f32, usize, usize, usize) -> Hr, me.f, &mut v, format, flags, most, told, sent, chained) };
                if r == OK { *out = make(Voice { v, old: me.old, _heard: h }, [&SOURCE]).given(0); }
                r
            }
            fn CreateSubmixVoice(me, out: *mut usize, n: u32, rate: u32, flags: u32, stage: u32, sends: *const u8, chain: *const u8) -> Hr {
                if out.is_null() { return INVALID }
                *out = 0;
                let (s, c) = (self::sends(sends), match Chain::of(chain) { Ok(c) => c, Err(e) => return e });
                let mut v = 0usize;
                let r = fa!("_CreateSubmixVoice", (usize, *mut usize, u32, u32, u32, u32, usize, usize) -> Hr, me.f, &mut v, n, rate, flags, stage, place_of(&s), Chain::at(&c));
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
audio_face! { AUDIO7 [OLD[0]] {
    fn GetDeviceCount(me, n: *mut u32) -> Hr { fa!("_GetDeviceCount", (usize, *mut u32) -> Hr, me.f, n) }
    fn GetDeviceDetails(me, i: u32, d: usize) -> Hr { fa!("_GetDeviceDetails", (usize, u32, usize) -> Hr, me.f, i, d) }
    fn Initialize(me, flags: u32, on: u32) -> Hr { fa!("_Initialize", (usize, u32, u32) -> Hr, me.f, flags, on) }
} {
    fn CreateMasteringVoice(me, out: *mut usize, n: u32, rate: u32, flags: u32, device: u32, chain: *const u8) -> Hr { me.master(out, n, rate, flags, device, chain) }
} }
audio_face! { AUDIO8 [facts::IID_IXAudio2] { } {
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
    // (2.7 and its debugging twin: from SharpDX, MIT, as the other ids of 2.7 here. 2.4 to 2.6 aren't here: nobody we may read has their ids)
    const ENGINE: [Guid; 2] = [guid("5A508685-A254-4FBA-9B82-9A24B00306AF"), guid("DB05EA35-0329-4D4B-A53A-6DEAD03D3852")];
    const REVERB: [Guid; 2] = [guid("6A93130E-1D53-41D1-A9CF-E758800BB179"), guid("C4F82DD4-CB4E-4CE1-8BDB-EE32D4198269")];
    const METER: [Guid; 2] = [guid("CAC1105F-619B-4D04-831A-44E1CBF12D57"), guid("2D9A0F9C-E67B-4B24-AB44-92B3E770C020")];
    let m: Maker = if ENGINE.contains(c) { old_engine } else if REVERB.contains(c) { reverb } else if METER.contains(c) { meter } else { return None };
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
            if old::on() { let f: unsafe extern "win64" fn(u32, u32, usize) -> Hr = std::mem::transmute(f); return f(mask, speed.to_bits(), h) }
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
pub fn sig(name: &str) -> Option<Sig> { ways::sig(name).filter(|_| place().is_some()) }
