//! Settings, Sound, "Quiet the room": a LADSPA plugin (label `hearth_quiet`, one channel at 48,000 a second) that PipeWire's filter chain
//! puts behind the microphone (hearth-pc-panel writes that chain). The listening itself is RNNoise in Rust: nnnoiseless, BSD-3-Clause.
//! RNNoise works on 480 samples at a time, whatever PipeWire hands over at once, so what comes out is 10 thousandths of a second behind.

use nnnoiseless::DenoiseState;
use std::os::raw::{c_char, c_float, c_int, c_ulong, c_void};

const FRAME: usize = DenoiseState::FRAME_SIZE;

pub struct Quiet {
    state: Box<DenoiseState<'static>>,
    heard: [f32; FRAME],
    ready: [f32; FRAME],
    at: usize,
}

impl Default for Quiet {
    fn default() -> Self {
        Quiet { state: DenoiseState::new(), heard: [0.0; FRAME], ready: [0.0; FRAME], at: 0 }
    }
}

impl Quiet {
    /// One sample in, one out.
    pub fn sample(&mut self, s: f32) -> f32 {
        let out = self.ready[self.at];
        // (RNNoise counts in the 16-bit numbers' range; something that isn't a number would stay in its memory for good)
        self.heard[self.at] = if s.is_finite() { s.clamp(-1.0, 1.0) * 32767.0 } else { 0.0 };
        self.at += 1;
        if self.at == FRAME {
            self.at = 0;
            self.state.process_frame(&mut self.ready, &self.heard);
            for r in &mut self.ready {
                *r = (*r / 32767.0).clamp(-1.0, 1.0);
            }
        }
        out
    }
}

struct Plugin {
    quiet: Quiet,
    ports: [*mut c_float; 2],
}

#[repr(C)]
pub struct Hint {
    what: c_int,
    low: c_float,
    high: c_float,
}

/// ladspa.h's LADSPA_Descriptor.
#[repr(C)]
pub struct Descriptor {
    id: c_ulong,
    label: *const c_char,
    properties: c_int,
    name: *const c_char,
    maker: *const c_char,
    copyright: *const c_char,
    port_count: c_ulong,
    port_kinds: *const c_int,
    port_names: *const *const c_char,
    port_hints: *const Hint,
    data: *mut c_void,
    instantiate: Option<unsafe extern "C" fn(*const Descriptor, c_ulong) -> *mut c_void>,
    connect_port: Option<unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_float)>,
    activate: Option<unsafe extern "C" fn(*mut c_void)>,
    run: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    run_adding: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    set_run_adding_gain: Option<unsafe extern "C" fn(*mut c_void, c_float)>,
    deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
}

struct Fixed<T>(T);
// SAFETY: what's in them never changes, and points only at other things that never change.
unsafe impl<T> Sync for Fixed<T> {}

static NAMES: Fixed<[*const c_char; 2]> = Fixed([c"In".as_ptr(), c"Out".as_ptr()]);
/// Sound in, sound out (LADSPA_PORT_AUDIO with _INPUT, with _OUTPUT).
static KINDS: [c_int; 2] = [8 | 1, 8 | 2];
static HINTS: [Hint; 2] = [Hint { what: 0, low: 0.0, high: 0.0 }, Hint { what: 0, low: 0.0, high: 0.0 }];
static DESCRIPTOR: Fixed<Descriptor> = Fixed(Descriptor {
    id: 0x4851, label: c"hearth_quiet".as_ptr(), properties: 0, name: c"Quiet the room".as_ptr(), maker: c"Dragongamer9".as_ptr(),
    copyright: c"nnnoiseless and RNNoise: BSD-3-Clause".as_ptr(), port_count: 2, port_kinds: KINDS.as_ptr(), port_names: NAMES.0.as_ptr(), port_hints: HINTS.as_ptr(),
    data: std::ptr::null_mut(), instantiate: Some(instantiate), connect_port: Some(connect_port), activate: Some(activate), run: Some(run),
    run_adding: None, set_run_adding_gain: None, deactivate: None, cleanup: Some(cleanup),
});

unsafe extern "C" fn instantiate(_: *const Descriptor, rate: c_ulong) -> *mut c_void {
    // (what it learned is about 48,000 a second: at another speed it would hear a voice as noise)
    if rate != 48_000 { return std::ptr::null_mut(); }
    Box::into_raw(Box::new(Plugin { quiet: Quiet::default(), ports: [std::ptr::null_mut(); 2] })) as *mut c_void
}

unsafe extern "C" fn connect_port(p: *mut c_void, port: c_ulong, to: *mut c_float) {
    if let Some(slot) = (*(p as *mut Plugin)).ports.get_mut(port as usize) { *slot = to; }
}

unsafe extern "C" fn activate(p: *mut c_void) {
    (*(p as *mut Plugin)).quiet = Quiet::default();
}

unsafe extern "C" fn run(p: *mut c_void, n: c_ulong) {
    let p = &mut *(p as *mut Plugin);
    let [from, to] = p.ports;
    if to.is_null() { return; }
    for i in 0..n as usize {
        // (both may be the same place, so one sample at a time)
        let s = if from.is_null() { 0.0 } else { *from.add(i) };
        *to.add(i) = p.quiet.sample(s);
    }
}

unsafe extern "C" fn cleanup(p: *mut c_void) {
    drop(Box::from_raw(p as *mut Plugin));
}

#[no_mangle]
pub extern "C" fn ladspa_descriptor(index: c_ulong) -> *const Descriptor {
    if index == 0 { &DESCRIPTOR.0 } else { std::ptr::null() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud(s: &[f32]) -> f32 { (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt() }

    /// Hiss like a fan's, the same every time.
    fn hiss(n: usize) -> Vec<f32> {
        let mut r = 0x2545_F491u32;
        (0..n).map(|_| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r as f32 / u32::MAX as f32 - 0.5) * 0.1 }).collect()
    }

    #[test]
    fn a_fan_goes_away_through_the_real_way_in() {
        unsafe {
            let d = &*ladspa_descriptor(0);
            assert!(ladspa_descriptor(1).is_null());
            assert!((d.instantiate.unwrap())(d, 44_100).is_null());
            let p = (d.instantiate.unwrap())(d, 48_000);
            (d.activate.unwrap())(p);
            let mut buf = hiss(96_000);
            let before = loud(&buf[48_000..]);
            // PipeWire's own sizes, in and out in the same place.
            for part in buf.chunks_mut(1024) {
                (d.connect_port.unwrap())(p, 0, part.as_mut_ptr());
                (d.connect_port.unwrap())(p, 1, part.as_mut_ptr());
                (d.run.unwrap())(p, part.len() as c_ulong);
            }
            let after = loud(&buf[48_000..]);
            assert!(after < before * 0.35, "{before} to {after}");
            (d.cleanup.unwrap())(p);
        }
    }

    #[test]
    fn nothing_strange_comes_out() {
        let mut q = Quiet::default();
        let out: Vec<f32> = (0..9600).map(|i| q.sample(if i % 97 == 0 { f32::NAN } else { (i as f32 * 0.05).sin() * 3.0 })).collect();
        assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(out[..FRAME].iter().all(|s| *s == 0.0), "one frame behind");
    }
}
