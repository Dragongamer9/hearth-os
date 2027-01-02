//! OpenGL (opengl32.dll), what older games and many tools draw with. As with Vulkan, Linux has the same functions and only the way they're called
//! differs (`opengl/calls.rs`). What ties them to a window is Windows' own (wgl, and the pixel formats in gdi32): that's done here with EGL.

use std::{cell::Cell, ffi::CStr, sync::{atomic::{AtomicUsize, Ordering::*}, Mutex, OnceLock}};

use crate::{run, win::*};

macro_rules! calls { ($( $how:ident $n:ident($($a:ident: $t:ty),*) -> $r:ty; )*) => {
    #[allow(non_camel_case_types, dead_code)]
    #[repr(usize)]
    enum At { $($n),* }
    pub const COUNT: usize = [$(stringify!($n)),*].len();
    mod turned {
        use super::*;
        $( #[allow(non_snake_case, clippy::too_many_arguments)] pub unsafe extern "win64" fn $n($($a: $t),*) -> $r { let f: unsafe extern "C" fn($($t),*) -> $r = std::mem::transmute(NOW[At::$n as usize].load(Relaxed)); f($($a),*) } )*
    }
    /// The same with what it takes, for a 32 bit program.
    pub fn types(name: &str) -> Option<crate::win::Sig> { match name { $( stringify!($n) => { const TAKES: &[(&str, usize)] = &[$( (stringify!($t), size_of::<$t>()) ),*]; const GIVES: &[(&str, usize)] = if size_of::<$r>() == 0 { &[] } else { &[(stringify!($r), size_of::<$r>())] }; Some(crate::win::Sig { at: turned::$n as *const () as usize, takes: TAKES, gives: GIVES }) } )* _ => None } }
    /// Its place in our list, the function a program calls, and whether opengl32.dll itself has it by name.
    pub fn look(name: &str) -> Option<(usize, usize, bool)> { match name { $( stringify!($n) => Some((At::$n as usize, turned::$n as *const () as usize, matches!(stringify!($how).as_bytes(), b"named"))), )* _ => None } }
} }
mod calls;
mod narrow;
use calls::{look, types, COUNT};

static NOW: [AtomicUsize; COUNT] = [const { AtomicUsize::new(0) }; COUNT];

// ---- EGL, by the numbers in its header
type Name = *const libc::c_char;
struct Egl {
    address: unsafe extern "C" fn(Name) -> usize, error: unsafe extern "C" fn() -> i32, bind: unsafe extern "C" fn(u32) -> u32,
    choose: unsafe extern "C" fn(usize, *const i32, *mut usize, i32, *mut i32) -> u32, context: unsafe extern "C" fn(usize, usize, usize, *const i32) -> usize, end: unsafe extern "C" fn(usize, usize) -> u32,
    unseen: unsafe extern "C" fn(usize, usize, *const i32) -> usize, window: unsafe extern "C" fn(usize, usize, usize, *const i32) -> usize,
    current: unsafe extern "C" fn(usize, usize, usize, usize) -> u32, swap: unsafe extern "C" fn(usize, usize) -> u32, wait: unsafe extern "C" fn(usize, i32) -> u32,
    display: usize, formats: Vec<Format>,
}
struct Format { config: usize, depth: i32, stencil: i32, samples: i32 }

fn egl() -> Option<&'static Egl> { static E: OnceLock<Option<Egl>> = OnceLock::new(); E.get_or_init(|| unsafe { open() }).as_ref() }
unsafe fn open() -> Option<Egl> {
    let l = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
    if l.is_null() { return None }
    macro_rules! get { ($n:literal) => { { let p = libc::dlsym(l, $n.as_ptr()); if p.is_null() { return None } std::mem::transmute(p) } } }
    let on: unsafe extern "C" fn(u32, usize, *const isize) -> usize = get!(c"eglGetPlatformDisplay");
    let begin: unsafe extern "C" fn(usize, *mut i32, *mut i32) -> u32 = get!(c"eglInitialize");
    let started = |d: usize| { let (mut a, mut b) = (0, 0); d != 0 && begin(d, &mut a, &mut b) != 0 };
    // (on the desktop; or, for drawing nobody sees, without any)
    let display = match desktop() { Some(d) => on(0x31d8, d, std::ptr::null()), None => on(0x31dd, 0, std::ptr::null()) };
    if !started(display) { return None }
    let mut e = Egl { address: get!(c"eglGetProcAddress"), error: get!(c"eglGetError"), bind: get!(c"eglBindAPI"), choose: get!(c"eglChooseConfig"), context: get!(c"eglCreateContext"), end: get!(c"eglDestroyContext"), unseen: get!(c"eglCreatePbufferSurface"), window: get!(c"eglCreateWindowSurface"), current: get!(c"eglMakeCurrent"), swap: get!(c"eglSwapBuffers"), wait: get!(c"eglSwapInterval"), display, formats: Vec::new() };
    // (on the desktop there's nothing but windows to draw in)
    let about: unsafe extern "C" fn(usize, usize, i32, *mut i32) -> u32 = get!(c"eglGetConfigAttrib");
    let kind = if desktop().is_some() { 4 } else { 1 };
    for (depth, stencil, samples) in [(24, 8, 0), (24, 8, 2), (24, 8, 4), (24, 8, 8), (0, 0, 0)] {
        let want = [0x3033, kind, 0x3040, 8, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3025, depth, 0x3026, stencil, 0x3032, (samples > 0) as i32, 0x3031, samples, 0x3038];
        // In a window how see-through a dot is means nothing on Windows, and games leave anything there: there it's one without that.
        let mut want = want;
        if kind == 4 { want[11] = 0; }
        let (mut all, mut n) = ([0usize; 128], 0);
        if (e.choose)(display, want.as_ptr(), all.as_mut_ptr(), 128, &mut n) == 0 || n < 1 { continue }
        let is = |c: usize, what: i32| { let mut v = 0; about(display, c, what, &mut v); v };
        let config = all[..n as usize].iter().copied().find(|c| kind == 4 && is(*c, 0x3021) == 0 && is(*c, 0x3024) == 8 && is(*c, 0x3031) == samples).unwrap_or(all[0]);
        e.formats.push(Format { config, depth, stencil, samples });
    }
    (!e.formats.is_empty()).then_some(e)
}

// ---- windows
/// The desktop's connection (wl_display), if the program has one. Asked once, before anything is drawn.
fn desktop() -> Option<usize> { crate::user::desk::display() }
/// Which window that's for drawing in.
fn window_of(dc: usize) -> Option<Handle> { Some(crate::gdi::with(dc, 0, |d| d.hwnd)).filter(|h| *h != 0) }
/// What a DC draws in: its window, which may give out another DC each time, or only itself.
fn spot(dc: usize) -> usize { window_of(dc).unwrap_or(dc) }

/// What's drawn in: each DC's pixel format, and the surface made for it with its first context. `real`: Wayland's own part of a window (wl_egl_window).
struct Place { dc: usize, format: usize, surface: usize, real: usize, size: (u32, u32) }
static PLACES: Mutex<Vec<Place>> = Mutex::new(Vec::new());
/// Each context and its pixel format.
static CONTEXTS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
thread_local! { static CURRENT: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; }

unsafe fn wayland(n: &CStr) -> usize { static L: OnceLock<usize> = OnceLock::new(); let l = *L.get_or_init(|| libc::dlopen(c"libwayland-egl.so.1".as_ptr(), libc::RTLD_NOW) as usize); if l == 0 { 0 } else { libc::dlsym(l as _, n.as_ptr()) as usize } }
/// The surface of a DC, made now if it has none, as big as its window is now.
unsafe fn surface(e: &Egl, dc: usize, format: usize) -> usize {
    let mut all = PLACES.lock().unwrap();
    let i = all.iter().position(|p| p.dc == spot(dc)).unwrap_or_else(|| { all.push(Place { dc: spot(dc), format, surface: 0, real: 0, size: (0, 0) }); all.len() - 1 });
    let p = &mut all[i];
    let window = window_of(dc);
    let size = window.and_then(crate::vulkan::size_of_window).unwrap_or((640, 480));
    let Some(f) = e.formats.get(p.format.wrapping_sub(1)) else { return 0 };
    if p.surface == 0 {
        let at = window.and_then(crate::vulkan::surface_of);
        if let Some((_, s)) = at {
            let make = wayland(c"wl_egl_window_create");
            if make == 0 { return 0 }
            let make: unsafe extern "C" fn(usize, i32, i32) -> usize = std::mem::transmute(make);
            p.real = make(s, size.0.max(1) as i32, size.1.max(1) as i32);
            // (a format that has see-through dots after all: the desktop is told not to look at them, EGL_EXT_present_opaque, if it can be)
            p.surface = (e.window)(e.display, f.config, p.real, [0x31df, 1, 0x3038].as_ptr());
            if p.surface == 0 { p.surface = (e.window)(e.display, f.config, p.real, std::ptr::null()); }
        } else {
            p.surface = (e.unseen)(e.display, f.config, [0x3057, size.0 as i32, 0x3056, size.1 as i32, 0x3038].as_ptr());
        }
        p.size = size;
    } else if p.real != 0 && p.size != size {
        let to = wayland(c"wl_egl_window_resize");
        if to != 0 { let to: unsafe extern "C" fn(usize, i32, i32, i32, i32) = std::mem::transmute(to); to(p.real, size.0.max(1) as i32, size.1.max(1) as i32, 0, 0); p.size = size; }
    }
    p.surface
}

unsafe fn load(at: usize, name: &str) -> bool {
    if NOW[at].load(Acquire) != 0 { return true }
    let (Some(e), Ok(n)) = (egl(), std::ffi::CString::new(name)) else { return false };
    let r = (e.address)(n.as_ptr());
    if r != 0 { NOW[at].store(r, Release); }
    r != 0
}
unsafe extern "C" fn nothing() -> ! { crate::crt::flush_all(); eprintln!("the program draws with OpenGL, which this PC doesn't have"); libc::_exit(120) }

pub fn find(name: &str) -> Option<usize> {
    if let Some(f) = mine::find(name).filter(|_| !matches!(name, "glDebugMessageCallback" | "glDebugMessageCallbackARB" | "glDebugMessageCallbackAMD") && !later(name)) { return Some(f) }
    if !name.starts_with("gl") { return None }
    let (at, f, named) = look(name)?;
    if !named { return None }
    if run::ABOUT.get().is_some() && !unsafe { load(at, name) } { NOW[at].store(nothing as *const () as usize, Release); }
    Some(f)
}
/// For a 32 bit program: whether it's one that's here (as `find`, or asked for and found), and isn't one whose lists nobody knows the length of.
fn there(name: &str) -> bool { find(name).is_some() || (!narrow::NOT_HERE.contains(&name) && look(name).is_some_and(|l| NOW[l.0].load(Acquire) != 0)) || (later(name) && mine::find(name).is_some()) }
pub fn narrowed(name: &str) -> Option<(usize, u32)> { if name.starts_with("gl") && there(name) { crate::vulkan::small::link(narrow::CALLS, name, look(name)?.1) } else { None } }
pub fn sig(name: &str) -> Option<Sig> { if !there(name) { return None } mine::sig(name).or_else(|| types(name)) }

/// The ones of wgl that are only to be had by asking.
fn later(n: &str) -> bool { n.starts_with("wgl") && (n.ends_with("ARB") || n.ends_with("EXT")) }

const SAID: &str = "WGL_ARB_extensions_string WGL_EXT_extensions_string WGL_ARB_pixel_format WGL_ARB_multisample WGL_ARB_create_context WGL_ARB_create_context_profile WGL_EXT_swap_control";

/// What one pixel format has, by the numbers of WGL_ARB_pixel_format.
fn has(f: &Format, all: usize, what: i32) -> i32 {
    match what {
        0x2000 => all as i32,
        0x2001 | 0x2010 | 0x2011 => 1,                          // drawn in a window, by OpenGL, and shown when it's done
        0x2003 => 0x2027,                                       // by the graphics card
        0x2007 => 0x2029,                                       // (what was shown isn't kept)
        0x2013 => 0x202b,                                       // red, green, blue, alpha
        0x2014 => 32,
        0x2015 | 0x2017 | 0x2019 | 0x201b => 8,
        0x2016 => 16, 0x2018 => 8, 0x201c => 24,
        0x2022 => f.depth, 0x2023 => f.stencil,
        0x2041 => (f.samples > 0) as i32, 0x2042 => f.samples,
        _ => 0,
    }
}
/// Whether that's enough for one who asks for `want`.
fn enough(f: &Format, all: usize, what: i32, want: i32) -> bool {
    match what {
        0x2001 | 0x2003 | 0x2010 | 0x2011 | 0x2013 => has(f, all, what) == want || (what == 0x2011 && want == 0),
        0x2007 => true,
        // Ones we have none of: then it has to ask for something else. (stereo, without a window, and lighter colors done by the card)
        0x2012 | 0x202d | 0x20a9 => want == 0,
        0x2014..=0x201b | 0x2022 | 0x2023 | 0x2041 | 0x2042 => has(f, all, what) >= want,
        _ => true,
    }
}

unsafe extern "C" fn told(from: u32, kind: u32, id: u32, how: u32, n: i32, t: usize, with: *const [usize; 2]) { run::at_home(); let f: extern "win64" fn(u32, u32, u32, u32, i32, usize, usize) = std::mem::transmute((*with)[0]); f(from, kind, id, how, n, t, (*with)[1]) }
unsafe extern "C" fn told_amd(id: u32, kind: u32, how: u32, n: i32, t: usize, with: *const [usize; 2]) { run::at_home(); let f: extern "win64" fn(u32, u32, u32, i32, usize, usize) = std::mem::transmute((*with)[0]); f(id, kind, how, n, t, (*with)[1]) }
unsafe fn tell_me(name: &str, ours: usize, f: Back, with: usize) {
    let Some((at, _, _)) = look(name).filter(|l| NOW[l.0].load(Acquire) != 0) else { return };
    let real: unsafe extern "C" fn(usize, usize) = std::mem::transmute(NOW[at].load(Acquire));
    if f == 0 { real(0, 0) } else { real(ours, crate::vulkan::called(f, with)) }
}

unsafe fn context(dc: usize, shared: usize, how: &[i32]) -> usize {
    let Some(e) = egl() else { set_error(2000); return 0 };
    let format = PLACES.lock().unwrap().iter().find(|p| p.dc == spot(dc)).map_or(0, |p| p.format);
    // (ERROR_INVALID_PIXEL_FORMAT: one has to be picked first)
    let Some(f) = e.formats.get(format.wrapping_sub(1)) else { set_error(2000); return 0 };
    (e.bind)(0x30a2);
    let c = (e.context)(e.display, f.config, shared, how.as_ptr());
    if c == 0 { (e.error)(); set_error(0xc007_2095); return 0 }
    CONTEXTS.lock().unwrap().push((c, format));
    c
}
unsafe fn describe(n: i32, size: u32, to: *mut u8) -> i32 {
    let Some(e) = egl() else { return 0 };
    let all = e.formats.len() as i32;
    if to.is_null() { return all }
    let Some(f) = e.formats.get((n as usize).wrapping_sub(1)).filter(|_| size >= 40) else { set_error(err::PARAMETER); return 0 };
    std::ptr::write_bytes(to, 0, 40);
    *(to as *mut [u16; 2]) = [40, 1];
    *(to.add(4) as *mut u32) = 1 | 4 | 0x20 | 0x8000;
    for (at, v) in [(9, 32), (10, 8), (11, 16), (12, 8), (13, 8), (14, 8), (16, 8), (17, 24), (23, f.depth as u8), (24, f.stencil as u8)] { *to.add(at) = v; }
    all
}

/// For who looks for what goes wrong (trace.rs): what OpenGL has to say about the call before.
pub unsafe fn went_wrong() -> Option<u32> { let (at, ..) = look("glGetError")?; if CURRENT.get().0 == 0 || !load(at, "glGetError") { return None } let f: unsafe extern "C" fn() -> u32 = std::mem::transmute(NOW[at].load(Acquire)); Some(f()).filter(|e| *e != 0) }
/// And a few dots of the picture that's about to be shown, and whether something went wrong in it.
unsafe fn shown() {
    let f = |n: &str| look(n).filter(|l| load(l.0, n)).map_or(0, |l| NOW[l.0].load(Acquire));
    let (get, read, wrong) = (f("glGetIntegerv"), f("glReadPixels"), f("glGetError"));
    if get == 0 || read == 0 || wrong == 0 { return }
    let get: unsafe extern "C" fn(u32, *mut i32) = std::mem::transmute(get);
    let read: unsafe extern "C" fn(i32, i32, i32, i32, u32, u32, *mut [u8; 4]) = std::mem::transmute(read);
    let wrong: unsafe extern "C" fn() -> u32 = std::mem::transmute(wrong);
    let (e, mut v, mut from, mut to, mut pack) = (wrong(), [0i32; 4], 0, 0, 0);
    get(0xba2, v.as_mut_ptr()); get(0x8caa, &mut from); get(0x8ca6, &mut to); get(0x88ed, &mut pack);
    let mut dots = [[0u8; 4]; 3];
    if pack == 0 { for (i, d) in dots.iter_mut().enumerate() { read(v[2] / 4 * (i as i32 + 1), v[3] / 2, 1, 1, 0x1908, 0x1401, d); } }
    // (and of what's drawn in before it goes to the window)
    let (bind, is) = (f("glBindFramebuffer"), f("glIsFramebuffer"));
    let mut others = Vec::new();
    if pack == 0 && bind != 0 && is != 0 {
        let bind: unsafe extern "C" fn(u32, u32) = std::mem::transmute(bind);
        let is: unsafe extern "C" fn(u32) -> u8 = std::mem::transmute(is);
        for n in (1..9).filter(|n| is(*n) != 0) { bind(0x8ca8, n); let mut d = [[0u8; 4]; 2]; for (i, d) in d.iter_mut().enumerate() { read(v[2] / 2, v[3] / 20 + i as i32 * v[3] / 2, 1, 1, 0x1908, 0x1401, d); } others.push((n, d)); }
        bind(0x8ca8, from as u32);
    }
    eprintln!("others {others:?}");
    eprintln!("a picture: error {e:#x}, drawn in {v:?}, read from {from}, drawn to {to}, dots {dots:?}, then {:#x}", wrong());
}

mod mine {
    use super::*;
    win! {
        // gdi32's: how what's drawn is kept.
        fn ChoosePixelFormat(dc: usize, want: usize) -> i32 { if egl().is_some() { 1 } else { 0 } }
        fn DescribePixelFormat(dc: usize, n: i32, size: u32, to: *mut u8) -> i32 { describe(n, size, to) }
        fn GetPixelFormat(dc: usize) -> i32 { PLACES.lock().unwrap().iter().find(|p| p.dc == spot(dc)).map_or(0, |p| p.format as i32) }
        fn SetPixelFormat(dc: usize, n: i32, want: usize) -> i32 {
            if n < 1 || n as usize > egl().map_or(0, |e| e.formats.len()) { set_error(2000); return 0 }
            let mut all = PLACES.lock().unwrap();
            // (once for each window, as on Windows)
            match all.iter().find(|p| p.dc == spot(dc)) { Some(p) if p.format != n as usize => { set_error(2000); 0 } Some(_) => 1, None => { all.push(Place { dc: spot(dc), format: n as usize, surface: 0, real: 0, size: (0, 0) }); 1 } }
        }
        fn SwapBuffers(dc: usize) -> i32 {
            let Some(e) = egl() else { return 0 };
            let s = PLACES.lock().unwrap().iter().find(|p| p.dc == spot(dc)).map_or((0, 0), |p| (p.surface, p.format));
            if s.0 == 0 { set_error(err::HANDLE); return 0 }
            if crate::trace::on() { shown(); }
            let r = (e.swap)(e.display, s.0) as i32;
            surface(e, dc, s.1);
            r
        }
        fn wglSwapBuffers(dc: usize) -> i32 { SwapBuffers(dc) }
        fn wglChoosePixelFormat(dc: usize, want: usize) -> i32 { ChoosePixelFormat(dc, want) }
        fn wglDescribePixelFormat(dc: usize, n: i32, size: u32, to: *mut u8) -> i32 { describe(n, size, to) }
        fn wglGetPixelFormat(dc: usize) -> i32 { GetPixelFormat(dc) }
        fn wglSetPixelFormat(dc: usize, n: i32, want: usize) -> i32 { SetPixelFormat(dc, n, want) }

        fn wglCreateContext(dc: usize) -> usize { context(dc, 0, &[0x3038]) }
        fn wglDeleteContext(c: usize) -> i32 {
            let Some(e) = egl() else { return 0 };
            if !CONTEXTS.lock().unwrap().iter().any(|x| x.0 == c) { set_error(err::HANDLE); return 0 }
            if CURRENT.get().0 == c { wglMakeCurrent(0, 0); }
            CONTEXTS.lock().unwrap().retain(|x| x.0 != c);
            (e.end)(e.display, c) as i32
        }
        fn wglMakeCurrent(dc: usize, c: usize) -> i32 {
            let Some(e) = egl() else { return 0 };
            (e.bind)(0x30a2);
            if c == 0 { CURRENT.set((0, 0)); return (e.current)(e.display, 0, 0, 0) as i32 }
            let Some(f) = CONTEXTS.lock().unwrap().iter().find(|x| x.0 == c).map(|x| x.1) else { set_error(err::HANDLE); return 0 };
            let s = surface(e, dc, f);
            if s == 0 || (e.current)(e.display, s, s, c) == 0 { set_error(err::HANDLE); return 0 }
            CURRENT.set((c, dc));
            1
        }
        fn wglGetCurrentContext() -> usize { CURRENT.get().0 }
        fn wglGetCurrentDC() -> usize { CURRENT.get().1 }
        fn wglGetProcAddress(name: *const libc::c_char) -> usize {
            if name.is_null() { return 0 }
            let Ok(t) = CStr::from_ptr(name).to_str() else { return 0 };
            let small = |f: usize| if crate::old::on() { crate::old::stub(t).unwrap_or(0) } else if crate::trace::on() { crate::trace::with(t, f) } else { f };
            if later(t) { return super::mine::find(t).map_or(0, small) }
            match look(t) { Some((at, f, false)) if load(at, t) => small(super::mine::find(t).unwrap_or(f)), _ => { set_error(err::NO_PROC); 0 } }
        }

        fn wglGetExtensionsStringARB(dc: usize) -> usize { static T: OnceLock<usize> = OnceLock::new(); *T.get_or_init(|| { let p = crate::old::malloc(SAID.len() + 1); put(SAID.as_bytes(), p as *mut u8, SAID.len() + 1); p }) }
        fn wglGetExtensionsStringEXT() -> usize { wglGetExtensionsStringARB(0) }
        fn wglSwapIntervalEXT(n: i32) -> i32 { let Some(e) = egl() else { return 0 }; EVERY.with(|x| x.set(n)); (e.wait)(e.display, n.abs()) as i32 }
        fn wglGetSwapIntervalEXT() -> i32 { EVERY.with(Cell::get) }
        fn wglCreateContextAttribsARB(dc: usize, shared: usize, asked: *const i32) -> usize {
            let (mut how, mut p) = (Vec::new(), asked);
            while !p.is_null() && *p != 0 {
                let (k, v) = (*p, *p.add(1));
                p = p.add(2);
                match k {
                    0x2091 => how.extend([0x3098, v]),
                    0x2092 => how.extend([0x30fb, v]),
                    0x2093 if v == 0 => {}
                    // (kept an eye on, without what's old, and never reading what isn't its own)
                    0x2094 => for (bit, what) in [(1, 0x31b0), (2, 0x31b1), (4, 0x31b2)] { if v & bit != 0 { how.extend([what, 1]); } },
                    0x9126 if v == 1 || v == 2 => how.extend([0x30fd, v]),
                    // (ERROR_INVALID_PROFILE_ARB: the one for phones isn't done)
                    0x9126 => { set_error(0xc007_2096); return 0 }
                    _ => { set_error(err::PARAMETER); return 0 }
                }
            }
            how.push(0x3038);
            context(dc, shared, &how)
        }
        fn wglChoosePixelFormatARB(dc: usize, want: *const i32, real: *const f32, most: u32, to: *mut i32, n: *mut u32) -> i32 {
            let Some(e) = egl() else { return 0 };
            let (mut asked, mut p) = (Vec::new(), want);
            while !p.is_null() && *p != 0 { asked.push((*p, *p.add(1))); p = p.add(2); }
            let fit: Vec<i32> = e.formats.iter().enumerate().filter(|(_, f)| asked.iter().all(|(k, v)| enough(f, e.formats.len(), *k, *v))).map(|(i, _)| i as i32 + 1).collect();
            for (i, v) in fit.iter().take(most as usize).enumerate() { *to.add(i) = *v; }
            *n = fit.len().min(most as usize) as u32;
            1
        }
        fn wglGetPixelFormatAttribivARB(dc: usize, format: i32, layer: i32, n: u32, what: *const i32, to: *mut i32) -> i32 {
            let Some(e) = egl() else { return 0 };
            let f = e.formats.get((format as usize).wrapping_sub(1));
            for i in 0..n as usize { *to.add(i) = match (f, *what.add(i)) { (_, 0x2000) => e.formats.len() as i32, (Some(f), k) => has(f, e.formats.len(), k), _ => { set_error(2000); return 0 } }; }
            1
        }
        fn glDebugMessageCallback(f: Back, with: usize) { tell_me("glDebugMessageCallback", told as *const () as usize, f, with) }
        fn glDebugMessageCallbackARB(f: Back, with: usize) { tell_me("glDebugMessageCallbackARB", told as *const () as usize, f, with) }
        fn glDebugMessageCallbackAMD(f: Back, with: usize) { tell_me("glDebugMessageCallbackAMD", told_amd as *const () as usize, f, with) }
    }
}
thread_local! { static EVERY: Cell<i32> = const { Cell::new(1) }; }

#[cfg(test)]
mod tests {
    use super::*;

    static GOT: Mutex<Vec<f64>> = Mutex::new(Vec::new());
    unsafe extern "C" fn color(r: f64, g: f64, b: f64, a: f64) { *GOT.lock().unwrap() = vec![r, g, b, a]; }

    #[test]
    fn what_a_program_gives_arrives_in_its_order() {
        unsafe {
            let (at, f, named) = look("glColor4d").unwrap();
            assert!(named);
            NOW[at].store(color as *const () as usize, SeqCst);
            let f: extern "win64" fn(f64, f64, f64, f64) = std::mem::transmute(f);
            f(0.25, 0.5, 0.75, 1.0);
            assert_eq!(*GOT.lock().unwrap(), [0.25, 0.5, 0.75, 1.0]);
        }
    }

    #[test]
    fn by_name_only_what_windows_own_has() {
        assert!(find("glBegin").is_some() && find("wglCreateContext").is_some() && find("SwapBuffers").is_some());
        assert!(find("glCreateShader").is_none() && find("wglSwapIntervalEXT").is_none() && find("glDebugMessageCallback").is_none());
    }

    #[test]
    fn a_pixel_format_is_enough_or_isnt() {
        let f = Format { config: 0, depth: 24, stencil: 8, samples: 4 };
        assert!(enough(&f, 1, 0x2022, 16) && enough(&f, 1, 0x2042, 4) && !enough(&f, 1, 0x2042, 8) && !enough(&f, 1, 0x20a9, 1) && !enough(&f, 1, 0x2013, 0x202c));
    }
}
