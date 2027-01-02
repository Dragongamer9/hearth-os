//! Vulkan (vulkan-1.dll), what games and Direct3D's finished .dlls draw with: Linux has the same one, and what's given and given back looks the same in
//! memory. Only the way a function is called differs, so every one of them (`vulkan/calls.rs`) is turned around here on its way to Linux' own, and
//! what the program wants to be called back for is turned around the other way. What's really different is a window: see `surface_of`.

use std::{collections::HashMap, ffi::CStr, sync::{atomic::{AtomicU64, AtomicUsize, Ordering::*}, Mutex, OnceLock}};

use crate::{old, run, win::*};

/// How something goes from the program to Linux: nearly always just as it is.
trait Given: Copy { #[inline(always)] unsafe fn given(self) -> Self { self } }
impl Given for u64 {}
impl Given for usize {}
impl Given for u32 {}
impl Given for i32 {}
impl Given for u16 {}
impl Given for f32 {}

/// Who keeps the program's memory for Vulkan (VkAllocationCallbacks), mostly nobody: functions of its own, so they're turned around.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Keeper(*const [usize; 6]);
impl Given for Keeper { #[inline(always)] unsafe fn given(self) -> Self { if self.0.is_null() { self } else { kept_by(self) } } }

macro_rules! calls { ($( $how:ident $n:ident($($a:ident: $t:ty),*) -> $r:ty; )*) => {
    #[allow(non_camel_case_types, dead_code)]
    #[derive(Clone, Copy)]
    #[repr(usize)]
    pub enum At { $($n),* }
    pub const COUNT: usize = [$(stringify!($n)),*].len();
    mod turned {
        use super::*;
        $( #[allow(non_snake_case, clippy::too_many_arguments)] pub unsafe extern "win64" fn $n($($a: $t),*) -> $r { let f: unsafe extern "C" fn($($t),*) -> $r = std::mem::transmute(NOW[At::$n as usize].load(Relaxed)); f($($a.given()),*) } )*
    }
    /// Its place in our lists, the function a program calls, and whether vulkan-1.dll itself has it by name.
    pub fn look(name: &str) -> Option<(usize, usize, bool)> { match name { $( stringify!($n) => Some((At::$n as usize, turned::$n as *const () as usize, matches!(stringify!($how).as_bytes(), b"named"))), )* _ => None } }
} }
mod calls;
mod narrow;
pub mod small;
use calls::{look, At, COUNT};

/// Linux' own functions: the ones called now, and the ones that are right for every graphics card there is. With only one in use its driver is called
/// straight away (what vkGetDeviceProcAddr is for), with more Vulkan's own library finds out whose it is.
static NOW: [AtomicUsize; COUNT] = [const { AtomicUsize::new(0) }; COUNT];
static WIDE: [AtomicUsize; COUNT] = [const { AtomicUsize::new(0) }; COUNT];
static DEVICES: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static INSTANCE: AtomicU64 = AtomicU64::new(0);

fn library() -> usize { static L: OnceLock<usize> = OnceLock::new(); *L.get_or_init(|| unsafe { libc::dlopen(c"libvulkan.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) as usize }) }
/// Whether this PC has Vulkan at all: without it vulkan-1.dll isn't here either, as on a Windows without a driver.
pub fn here() -> bool { library() != 0 }
unsafe fn exported(name: &CStr) -> usize { if here() { libc::dlsym(library() as _, name.as_ptr()) as usize } else { 0 } }
unsafe fn ask(instance: u64, name: &CStr) -> usize {
    static F: OnceLock<usize> = OnceLock::new();
    let f = *F.get_or_init(|| exported(c"vkGetInstanceProcAddr"));
    if f == 0 { return 0 }
    let f: unsafe extern "C" fn(u64, *const libc::c_char) -> usize = std::mem::transmute(f);
    f(instance, name.as_ptr())
}
unsafe extern "C" fn nothing() -> ! { crate::crt::flush_all(); eprintln!("the program asked Vulkan for something this PC's graphics driver doesn't have"); libc::_exit(120) }
fn wide_open(at: usize, real: usize) { WIDE[at].store(real, Release); let n = NOW[at].load(Acquire); if n == 0 || n == nothing as *const () as usize { NOW[at].store(real, Release); } }
/// Linux' own one of that name, for our own use.
unsafe fn real(at: At, name: &CStr) -> usize {
    let at = at as usize;
    if NOW[at].load(Acquire) == 0 { let r = match exported(name) { 0 => ask(INSTANCE.load(Acquire), name), r => r }; if r != 0 { wide_open(at, r); } }
    NOW[at].load(Acquire)
}
/// Calls Linux' own one, or gives `or` when there is none.
macro_rules! linux { ($n:ident($($a:expr => $t:ty),*) or $or:expr) => { match real(At::$n, CStr::from_bytes_with_nul_unchecked(concat!(stringify!($n), "\0").as_bytes())) { 0 => $or, f => { let f: unsafe extern "C" fn($($t),*) -> i32 = std::mem::transmute(f); f($($a),*) } } } }

/// For who looks at what's called (trace.rs). A 32 bit program is given something else for it anyway.
fn counted(name: &str, f: usize) -> usize { if crate::trace::on() && !old::on() { crate::trace::with(name, f) } else { f } }

pub fn find(name: &str) -> Option<usize> {
    if !name.starts_with("vk") { return None }
    if name == "vkCreateWin32SurfaceKHR" || name == "vkGetPhysicalDeviceWin32PresentationSupportKHR" { return mine::find(name) }
    let (at, f, named) = look(name)?;
    if !named { return None }
    // (asked only what's here, nothing of Vulkan's is loaded)
    if run::ABOUT.get().is_some() && NOW[at].load(Acquire) == 0 { unsafe { let n = std::ffi::CString::new(name).ok()?; let r = exported(&n); wide_open(at, if r == 0 { nothing as *const () as usize } else { r }); } }
    Some(mine::find(name).unwrap_or(f))
}

/// The same for a 32 bit program: what small.rs needs to know of it, and how many bytes it takes off the stack.
pub fn narrowed(name: &str) -> Option<(usize, u32)> {
    if !name.starts_with("vk") { return None }
    let f = match find(name) {
        Some(f) => f,
        // (one that was asked for and found: every other isn't in vulkan-1.dll)
        None => { let (at, f, _) = look(name)?; if NOW[at].load(Acquire) == 0 { return None } mine::find(name).unwrap_or(f) }
    };
    small::of_vulkan(name, f)
}

// ---- what calls the program back
/// An address the program gave: of a 32 bit one only 4 bytes count.
fn whole(p: usize) -> usize { if old::on() { p as u32 as usize } else { p } }
unsafe fn kept_by(k: Keeper) -> Keeper {
    static ALL: Mutex<Option<HashMap<[usize; 6], usize>>> = Mutex::new(None);
    let was = *k.0;
    let mut all = ALL.lock().unwrap();
    Keeper(*all.get_or_insert_with(HashMap::new).entry(was).or_insert_with(|| {
        let theirs = Box::leak(Box::new(was)) as *const _ as usize;
        let if_any = |n: usize, f: usize| if was[n] == 0 { 0 } else { f };
        Box::leak(Box::new([theirs, k_give as *const () as usize, k_more as *const () as usize, k_take as *const () as usize, if_any(4, k_given as *const () as usize), if_any(5, k_taken as *const () as usize)])) as *const _ as usize
    }) as *const [usize; 6])
}
type Theirs = *const [usize; 6];
unsafe extern "C" fn k_give(t: Theirs, size: usize, align: usize, scope: u32) -> usize { run::at_home(); let f: extern "win64" fn(usize, usize, usize, u32) -> usize = std::mem::transmute((*t)[1]); whole(f((*t)[0], size, align, scope)) }
unsafe extern "C" fn k_more(t: Theirs, p: usize, size: usize, align: usize, scope: u32) -> usize { run::at_home(); let f: extern "win64" fn(usize, usize, usize, usize, u32) -> usize = std::mem::transmute((*t)[2]); whole(f((*t)[0], p, size, align, scope)) }
unsafe extern "C" fn k_take(t: Theirs, p: usize) { run::at_home(); let f: extern "win64" fn(usize, usize) = std::mem::transmute((*t)[3]); f((*t)[0], p) }
unsafe extern "C" fn k_given(t: Theirs, size: usize, kind: u32, scope: u32) { run::at_home(); let f: extern "win64" fn(usize, usize, u32, u32) = std::mem::transmute((*t)[4]); f((*t)[0], size, kind, scope) }
unsafe extern "C" fn k_taken(t: Theirs, size: usize, kind: u32, scope: u32) { run::at_home(); let f: extern "win64" fn(usize, usize, u32, u32) = std::mem::transmute((*t)[5]); f((*t)[0], size, kind, scope) }

/// A function of the program's and what it wants with it, kept as long as it runs.
pub fn called(f: usize, with: usize) -> usize {
    static ALL: Mutex<Option<HashMap<(usize, usize), usize>>> = Mutex::new(None);
    *ALL.lock().unwrap().get_or_insert_with(HashMap::new).entry((f, with)).or_insert_with(|| Box::leak(Box::new([f, with])) as *const _ as usize)
}
unsafe extern "C" fn said(how: u32, kind: u32, what: u64, t: *const [usize; 2]) -> u32 {
    run::at_home();
    let f: extern "win64" fn(u32, u32, u64, usize) -> u32 = std::mem::transmute((*t)[0]);
    if old::on() { let w = small::told(narrow::SAID, what as usize); return f(how, kind, w.at() as u64, (*t)[1]) }
    f(how, kind, what, (*t)[1])
}
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn reported(how: u32, kind: u32, object: u64, at: usize, code: i32, who: usize, what: usize, t: *const [usize; 2]) -> u32 { run::at_home(); let f: extern "win64" fn(u32, u32, u64, usize, i32, usize, usize, usize) -> u32 = std::mem::transmute((*t)[0]); f(how, kind, object, at, code, who, what, (*t)[1]) }

const MESSENGER: u32 = 1_000_128_004;
const REPORT: u32 = 1_000_011_000;
/// What can hang on a VkInstanceCreateInfo, copied, with the functions in it turned around. (kind of structure: its size, all from the list of Vulkan's)
unsafe fn hanging(first: u64) -> Vec<Vec<u64>> {
    let (mut out, mut p) = (Vec::<Vec<u64>>::new(), first as *const u64);
    while !p.is_null() {
        let kind = *(p as *const u32);
        if let Some(n) = match kind { MESSENGER => Some(6), REPORT => Some(5), 1_000_061_000 | 1_000_496_000 => Some(4), 1_000_247_000 => Some(6), _ => None } {
            let mut v = std::slice::from_raw_parts(p, n).to_vec();
            v[1] = 0;
            if kind == MESSENGER { (v[4], v[5]) = (said as *const () as u64, called(v[4] as usize, v[5] as usize) as u64); }
            if kind == REPORT { (v[3], v[4]) = (reported as *const () as u64, called(v[3] as usize, v[4] as usize) as u64); }
            if let Some(l) = out.last_mut() { l[1] = v.as_ptr() as u64; }
            out.push(v);
        }
        p = *p.add(1) as *const u64;
    }
    out
}

// ---- what the driver can do besides, as a Windows one would say it
type Ext = [u8; 260];
fn ext_name(e: &Ext) -> &[u8] { &e[..e[..256].iter().position(|b| *b == 0).unwrap_or(256)] }
unsafe fn all_of(mut ask: impl FnMut(*mut u32, *mut Ext) -> i32) -> Result<Vec<Ext>, i32> {
    loop {
        let mut n = 0;
        let r = ask(&mut n, std::ptr::null_mut());
        if r < 0 { return Err(r) }
        let mut v = vec![[0u8; 260]; n as usize];
        let r = ask(&mut n, v.as_mut_ptr());
        if r < 0 { return Err(r) }
        v.truncate(n as usize);
        // (5: there were more by then)
        if r != 5 { return Ok(v) }
    }
}
unsafe fn answer(v: Vec<Ext>, n: *mut u32, to: *mut Ext) -> i32 {
    if to.is_null() { *n = v.len() as u32; return 0 }
    let m = v.len().min(*n as usize);
    std::ptr::copy_nonoverlapping(v.as_ptr(), to, m);
    *n = m as u32;
    if m < v.len() { 5 } else { 0 }
}
/// What a 32 bit program can't have yet isn't offered to it.
fn offered(e: &Ext) -> bool { !old::on() || !narrow::NOT_HERE.iter().any(|n| n.as_bytes() == ext_name(e)) }
const WAYLAND: &[u8] = b"VK_KHR_wayland_surface";
const UNSEEN: &[u8] = b"VK_EXT_headless_surface";
const WIN32: &[u8] = b"VK_KHR_win32_surface";
unsafe fn instance_exts(layer: u64) -> Result<Vec<Ext>, i32> { all_of(|n, p| linux!(vkEnumerateInstanceExtensionProperties(layer => u64, n => *mut u32, p => *mut Ext) or -9)) }

// ---- windows
/// What Wayland knows a program's window by: its connection (wl_display) and the surface pictures for it go to (wl_surface). None: that window isn't on a
/// screen, and what's drawn in it is seen by nobody.
pub fn surface_of(window: Handle) -> Option<(usize, usize)> { crate::user::desk::game(window) }
/// How big the inside of that window is, in the pixels a program draws: on Windows a picture to show is always as big as its window, and Wayland leaves it
/// to the program.
pub fn size_of_window(window: Handle) -> Option<(u32, u32)> { if !crate::user::exists(window) { return None } let r = crate::user::size_of(window, false); Some((r.w().max(1) as u32, r.h().max(1) as u32)) }

/// Each row of pictures for a window, and how big the window was when it was made. Windows says when they don't fit any more, and games wait for that.
static SWAPS: Mutex<Vec<(u64, Handle, (u32, u32))>> = Mutex::new(Vec::new());
fn outgrown(swap: u64) -> bool { let s = SWAPS.lock().unwrap().iter().find(|s| s.0 == swap).copied(); s.is_some_and(|s| size_of_window(s.1).is_some_and(|n| n != s.2)) }
const OUTGROWN: i32 = -1_000_001_004;

static SURFACES: Mutex<Vec<(u64, Handle)>> = Mutex::new(Vec::new());
/// VkSurfaceCapabilitiesKHR: how big the pictures are (third and fourth number).
unsafe fn sized(surface: u64, caps: *mut u32) {
    if *caps.add(2) != u32::MAX { return }
    let w = SURFACES.lock().unwrap().iter().find(|s| s.0 == surface).map(|s| s.1);
    if let Some((x, y)) = w.and_then(size_of_window) { (*caps.add(2), *caps.add(3)) = (x, y); }
}

// ---- the card's memory where a 32 bit program reaches it
// Nearly always it's there by itself: nothing above is free (old/mod.rs), so that's where Linux puts what a driver asks for. But a driver may keep a place of
// its own from before, or choose one. Then it's told where, which takes VK_EXT_map_memory_placed; a driver without that can't show this program its memory,
// and that's said: to the program as Vulkan has it (VK_ERROR_MEMORY_MAP_FAILED), and in words.
/// Devices whose driver can be told.
static PLACED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// How big each piece of the card's memory is. (only kept for 32 bit programs)
static SIZES: Mutex<Option<HashMap<u64, u64>>> = Mutex::new(None);
const PLACE: &[u8] = b"VK_EXT_map_memory_placed";
const MAP2: &[u8] = b"VK_KHR_map_memory2";

/// VkDeviceCreateInfo in eights: with what it takes to say where memory goes, when this card's driver can. `keep`: what the new one points to.
unsafe fn with_places(card: u64, new: &mut [u64; 9], keep: &mut (Vec<u64>, [u64; 4])) -> bool {
    let Ok(all) = all_of(|n, p| linux!(vkEnumerateDeviceExtensionProperties(card => u64, 0 => u64, n => *mut u32, p => *mut Ext) or -3)) else { return false };
    if ![PLACE, MAP2].iter().all(|w| all.iter().any(|e| ext_name(e) == *w)) { return false }
    // (VkPhysicalDeviceMapMemoryPlacedFeaturesEXT, behind VkPhysicalDeviceFeatures2)
    let mut can = [1_000_272_000u64, 0, 0, 0];
    let mut ask = [0u64; 32];
    (ask[0], ask[1]) = (1_000_059_000, can.as_mut_ptr() as u64);
    linux!(vkGetPhysicalDeviceFeatures2(card => u64, ask.as_mut_ptr() => *mut u64) or 0);
    if std::ptr::read_volatile(&can[2]) as u32 == 0 { return false }
    let names = if new[6] as u32 == 0 { &[] } else { std::slice::from_raw_parts(new[7] as *const u64, new[6] as u32 as usize) };
    keep.0 = names.to_vec();
    for (w, c) in [(PLACE, c"VK_EXT_map_memory_placed"), (MAP2, c"VK_KHR_map_memory2")] { if !names.iter().any(|n| CStr::from_ptr(*n as _).to_bytes() == w) { keep.0.push(c.as_ptr() as u64); } }
    (new[6], new[7]) = (keep.0.len() as u64, keep.0.as_ptr() as u64);
    let mut p = new[1] as *mut u64;
    while !p.is_null() { if *(p as *const u32) == 1_000_272_000 { *(p.add(2) as *mut u32) = 1; return true } p = *p.add(1) as *mut u64; }
    keep.1 = [1_000_272_000, new[1], 1, 0];
    new[1] = keep.1.as_ptr() as u64;
    true
}
/// What a driver gave as the address of its memory, moved to where the program reaches it if it doesn't there.
unsafe fn within_reach(device: u64, memory: u64, offset: u64, out: *mut usize) -> i32 {
    if *out >> 32 == 0 { return 0 }
    let far = (*out).wrapping_sub(offset as usize) & !4095;
    linux!(vkUnmapMemory(device => u64, memory => u64) or 0);
    *out = 0;
    // (nothing up there may be left free, or the program's next memory would be there: see old/mod.rs)
    let n = SIZES.lock().unwrap().as_ref().and_then(|s| s.get(&memory).copied()).unwrap_or(4096) as usize;
    libc::mmap(far as _, n.next_multiple_of(4096), libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE | libc::MAP_FIXED_NOREPLACE, -1, 0);
    let failed = |why: &str| { static SAID: std::sync::Once = std::sync::Once::new(); SAID.call_once(|| eprintln!("This graphics driver's memory is out of a 32 bit program's reach: {why}")); -5 };
    if !PLACED.lock().unwrap().contains(&device) { return failed("the driver can't be told where to put it (VK_EXT_map_memory_placed)") }
    let Some(size) = SIZES.lock().unwrap().as_ref().and_then(|s| s.get(&memory).copied()) else { return failed("how big it is isn't known") };
    // All of it, from a place that's a whole number of 64 KB, which is as much as any card asks for.
    const SIXTY: usize = 65536;
    let all = size as usize + 2 * SIXTY;
    let room = libc::mmap(std::ptr::null_mut(), all, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0);
    if room == libc::MAP_FAILED || room as usize >> 32 != 0 { return failed("there isn't enough room left below 4 GB") }
    let (room, end) = (room as usize, room as usize + all);
    let at = room.next_multiple_of(SIXTY);
    let to = (at + size as usize).next_multiple_of(4096);
    if at > room { libc::munmap(room as _, at - room); }
    libc::munmap(to as _, end - to);
    let place = [1_000_272_002u64, 0, at as u64];
    let how = [1_000_271_000u64, place.as_ptr() as u64, 1, memory, 0, u64::MAX];
    // (flags are four bytes, and so is what's beside them: a structure in eights is right as long as that's 0)
    let mut got = 0usize;
    let r = linux!(vkMapMemory2KHR(device => u64, how.as_ptr() => *const u64, &mut got => *mut usize) or -5);
    if r != 0 || got >> 32 != 0 { libc::munmap(at as _, to - at); return failed("it was told where, and didn't") }
    *out = got + offset as usize;
    0
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct New { kind: u32, next: u64, flags: u32, app: u64, layers: u32, layer_names: u64, exts: u32, ext_names: *const *const libc::c_char }

/// The ones that are more than turned around.
mod mine {
    use super::*;
    win! {
        fn vkGetInstanceProcAddr(instance: u64, name: *const libc::c_char) -> usize {
            if name.is_null() { return 0 }
            let n = CStr::from_ptr(name);
            let Ok(t) = n.to_str() else { return 0 };
            if t == "vkGetInstanceProcAddr" || (instance != 0 && matches!(t, "vkCreateWin32SurfaceKHR" | "vkGetPhysicalDeviceWin32PresentationSupportKHR")) { return super::mine::find(t).unwrap_or(0) }
            let Some((at, f, _)) = look(t) else { return 0 };
            let r = ask(instance, n);
            if r == 0 { return 0 }
            wide_open(at, r);
            counted(t, super::mine::find(t).unwrap_or(f))
        }
        fn vkGetDeviceProcAddr(device: u64, name: *const libc::c_char) -> usize {
            if name.is_null() { return 0 }
            let n = CStr::from_ptr(name);
            let Some((at, f, _)) = n.to_str().ok().and_then(look) else { return 0 };
            let g = real(At::vkGetDeviceProcAddr, c"vkGetDeviceProcAddr");
            if g == 0 { return 0 }
            let g: unsafe extern "C" fn(u64, *const libc::c_char) -> usize = std::mem::transmute(g);
            let r = g(device, name);
            if r == 0 { return 0 }
            let d = DEVICES.lock().unwrap();
            if WIDE[at].load(Acquire) == 0 { let w = ask(INSTANCE.load(Acquire), n); wide_open(at, if w == 0 { r } else { w }); }
            if d.len() == 1 { NOW[at].store(r, Release); }
            let t = n.to_str().unwrap_or("");
            counted(t, super::mine::find(t).unwrap_or(f))
        }
        fn vkEnumerateInstanceExtensionProperties(layer: u64, n: *mut u32, to: *mut Ext) -> i32 {
            let all = match instance_exts(layer) { Ok(a) => a, Err(e) => return e };
            let can = layer == 0 && all.iter().any(|e| [WAYLAND, UNSEEN].contains(&ext_name(e)));
            let mut all: Vec<Ext> = all.into_iter().filter(|e| !matches!(ext_name(e), WAYLAND | b"VK_KHR_xcb_surface" | b"VK_KHR_xlib_surface" | b"VK_EXT_acquire_xlib_display" | b"VK_EXT_acquire_drm_display" | b"VK_LUNARG_direct_driver_loading") && offered(e)).collect();
            if can { let mut e = [0; 260]; e[..WIN32.len()].copy_from_slice(WIN32); e[256] = 6; all.push(e); }
            answer(all, n, to)
        }
        fn vkEnumerateDeviceExtensionProperties(card: u64, layer: u64, n: *mut u32, to: *mut Ext) -> i32 {
            // (what gives out Linux' own numbers for files means nothing to a Windows program)
            match all_of(|n, p| linux!(vkEnumerateDeviceExtensionProperties(card => u64, layer => u64, n => *mut u32, p => *mut Ext) or -3)) {
                Ok(a) => answer(a.into_iter().filter(|e| !matches!(ext_name(e), b"VK_KHR_external_memory_fd" | b"VK_KHR_external_semaphore_fd" | b"VK_KHR_external_fence_fd" | b"VK_EXT_external_memory_dma_buf" | b"VK_EXT_device_memory_report") && offered(e)).collect(), n, to),
                Err(e) => e,
            }
        }
        fn vkCreateInstance(new: *const New, keeper: Keeper, out: *mut u64) -> i32 {
            let mut new = *new;
            let asked: Vec<*const libc::c_char> = if new.exts == 0 { Vec::new() } else { std::slice::from_raw_parts(new.ext_names, new.exts as usize).to_vec() };
            let is = |p: &*const libc::c_char, n: &[u8]| CStr::from_ptr(*p).to_bytes() == n;
            let mut names: Vec<*const libc::c_char> = asked.iter().copied().filter(|p| !is(p, WIN32)).collect();
            if names.len() < asked.len() {
                let all = instance_exts(0).unwrap_or_default();
                for (n, c) in [(WAYLAND, c"VK_KHR_wayland_surface"), (UNSEEN, c"VK_EXT_headless_surface")] { if all.iter().any(|e| ext_name(e) == n) && !names.iter().any(|p| is(p, n)) { names.push(c.as_ptr()); } }
            }
            (new.exts, new.ext_names) = (names.len() as u32, names.as_ptr());
            let hangs = hanging(new.next);
            new.next = hangs.first().map_or(0, |h| h.as_ptr() as u64);
            let r = linux!(vkCreateInstance(&new => *const New, keeper.given() => Keeper, out => *mut u64) or -9);
            if r == 0 { INSTANCE.store(*out, Release); }
            r
        }
        fn vkCreateDevice(card: u64, new: u64, keeper: Keeper, out: *mut u64) -> i32 {
            let mut d = DEVICES.lock().unwrap();
            let (mut mine, mut kept) = (*(new as *const [u64; 9]), (Vec::new(), [0; 4]));
            let placed = old::on() && with_places(card, &mut mine, &mut kept);
            let r = linux!(vkCreateDevice(card => u64, if placed { mine.as_ptr() as u64 } else { new } => u64, keeper.given() => Keeper, out => *mut u64) or -3);
            if r == 0 && placed { PLACED.lock().unwrap().push(*out); }
            if r == 0 { d.push(*out); for (n, w) in NOW.iter().zip(&WIDE) { let w = w.load(Acquire); if w != 0 { n.store(w, Release); } } }
            r
        }
        fn vkDestroyDevice(device: u64, keeper: Keeper) {
            let f = real(At::vkDestroyDevice, c"vkDestroyDevice");
            if f == 0 || device == 0 { return }
            let f: unsafe extern "C" fn(u64, Keeper) = std::mem::transmute(f);
            f(device, keeper.given());
            DEVICES.lock().unwrap().retain(|d| *d != device);
            PLACED.lock().unwrap().retain(|d| *d != device);
        }
        fn vkAllocateMemory(device: u64, how: *const [u64; 4], keeper: Keeper, out: *mut u64) -> i32 {
            let r = linux!(vkAllocateMemory(device => u64, how => *const [u64; 4], keeper.given() => Keeper, out => *mut u64) or -1);
            if r == 0 && old::on() { SIZES.lock().unwrap().get_or_insert_with(HashMap::new).insert(*out, (*how)[2]); }
            r
        }
        fn vkMapMemory(device: u64, memory: u64, offset: u64, size: u64, flags: u32, out: *mut usize) -> i32 {
            let r = linux!(vkMapMemory(device => u64, memory => u64, offset => u64, size => u64, flags => u32, out => *mut usize) or -5);
            if r == 0 && old::on() { within_reach(device, memory, offset, out) } else { r }
        }
        fn vkMapMemory2(device: u64, how: *const [u64; 6], out: *mut usize) -> i32 {
            let r = linux!(vkMapMemory2(device => u64, how => *const [u64; 6], out => *mut usize) or -5);
            if r == 0 && old::on() && (*how)[2] as u32 & 1 == 0 { within_reach(device, (*how)[3], (*how)[4], out) } else { r }
        }
        fn vkMapMemory2KHR(device: u64, how: *const [u64; 6], out: *mut usize) -> i32 {
            let r = linux!(vkMapMemory2KHR(device => u64, how => *const [u64; 6], out => *mut usize) or -5);
            if r == 0 && old::on() && (*how)[2] as u32 & 1 == 0 { within_reach(device, (*how)[3], (*how)[4], out) } else { r }
        }
        fn vkCreateDebugUtilsMessengerEXT(instance: u64, new: u64, keeper: Keeper, out: *mut u64) -> i32 {
            let h = hanging(new);
            linux!(vkCreateDebugUtilsMessengerEXT(instance => u64, h.first().map_or(new, |h| h.as_ptr() as u64) => u64, keeper.given() => Keeper, out => *mut u64) or -7)
        }
        fn vkCreateDebugReportCallbackEXT(instance: u64, new: u64, keeper: Keeper, out: *mut u64) -> i32 {
            let h = hanging(new);
            linux!(vkCreateDebugReportCallbackEXT(instance => u64, h.first().map_or(new, |h| h.as_ptr() as u64) => u64, keeper.given() => Keeper, out => *mut u64) or -7)
        }
        fn vkCreateWin32SurfaceKHR(instance: u64, new: *const [u64; 5], keeper: Keeper, out: *mut u64) -> i32 {
            let window = (*new)[4] as Handle;
            // (VkWaylandSurfaceCreateInfoKHR, or VkHeadlessSurfaceCreateInfoEXT, which has the same beginning)
            let (name, theirs) = match surface_of(window) { Some((d, s)) => (c"vkCreateWaylandSurfaceKHR", [1_000_006_000, 0, 0, d as u64, s as u64]), None => (c"vkCreateHeadlessSurfaceEXT", [1_000_256_000, 0, 0, 0, 0]) };
            let f = ask(instance, name);
            if f == 0 { return -7 }
            let f: unsafe extern "C" fn(u64, *const [u64; 5], Keeper, *mut u64) -> i32 = std::mem::transmute(f);
            let r = f(instance, &theirs, keeper.given(), out);
            if r == 0 { SURFACES.lock().unwrap().push((*out, window)); }
            r
        }
        fn vkGetPhysicalDeviceWin32PresentationSupportKHR(card: u64, family: u32) -> u32 { 1 }
        fn vkDestroySurfaceKHR(instance: u64, surface: u64, keeper: Keeper) {
            SURFACES.lock().unwrap().retain(|s| s.0 != surface);
            let f = real(At::vkDestroySurfaceKHR, c"vkDestroySurfaceKHR");
            if f != 0 { let f: unsafe extern "C" fn(u64, u64, Keeper) = std::mem::transmute(f); f(instance, surface, keeper.given()); }
        }
        fn vkCreateSwapchainKHR(device: u64, new: *const u64, keeper: Keeper, out: *mut u64) -> i32 {
            // (VkSwapchainCreateInfoKHR: its surface is the fourth one. The size is asked before: a window that grows meanwhile has outgrown it)
            let on = SURFACES.lock().unwrap().iter().find(|s| s.0 == *new.add(3)).map(|s| s.1);
            let size = on.and_then(size_of_window);
            let r = linux!(vkCreateSwapchainKHR(device => u64, new => *const u64, keeper.given() => Keeper, out => *mut u64) or -7);
            if let (0, Some(w), Some(z)) = (r, on, size) { SWAPS.lock().unwrap().push((*out, w, z)); }
            r
        }
        fn vkDestroySwapchainKHR(device: u64, swap: u64, keeper: Keeper) {
            SWAPS.lock().unwrap().retain(|s| s.0 != swap);
            let f = real(At::vkDestroySwapchainKHR, c"vkDestroySwapchainKHR");
            if f != 0 { let f: unsafe extern "C" fn(u64, u64, Keeper) = std::mem::transmute(f); f(device, swap, keeper.given()); }
        }
        fn vkAcquireNextImageKHR(device: u64, swap: u64, wait: u64, signal: u64, fence: u64, out: u64) -> i32 {
            if outgrown(swap) { return OUTGROWN }
            linux!(vkAcquireNextImageKHR(device => u64, swap => u64, wait => u64, signal => u64, fence => u64, out => u64) or -7)
        }
        fn vkAcquireNextImage2KHR(device: u64, of: *const u64, out: u64) -> i32 {
            if outgrown(*of.add(2)) { return OUTGROWN }
            linux!(vkAcquireNextImage2KHR(device => u64, of => *const u64, out => u64) or -7)
        }
        fn vkGetPhysicalDeviceSurfaceCapabilitiesKHR(card: u64, surface: u64, caps: *mut u32) -> i32 {
            let r = linux!(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(card => u64, surface => u64, caps => *mut u32) or -7);
            if r == 0 { sized(surface, caps); }
            r
        }
        fn vkGetPhysicalDeviceSurfaceCapabilities2KHR(card: u64, of: *const [u64; 3], caps: *mut u32) -> i32 {
            let r = linux!(vkGetPhysicalDeviceSurfaceCapabilities2KHR(card => u64, of => *const [u64; 3], caps => *mut u32) or -7);
            if r == 0 { sized((*of)[2], caps.add(4)); }
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static GOT: Mutex<Vec<f64>> = Mutex::new(Vec::new());
    unsafe extern "C" fn bias(c: u64, a: f32, b: f32, d: f32) { *GOT.lock().unwrap() = vec![c as f64, a as f64, b as f64, d as f64]; }
    #[allow(clippy::too_many_arguments)]
    unsafe extern "C" fn barrier(a: u64, b: u32, c: u32, d: u32, e: u32, f: u64, g: u32, h: u64, i: u32, j: u64) { *GOT.lock().unwrap() = vec![a as f64, b as f64, c as f64, d as f64, e as f64, f as f64, g as f64, h as f64, i as f64, j as f64]; }

    #[test]
    fn what_a_program_gives_arrives_in_its_order() {
        unsafe {
            NOW[At::vkCmdSetDepthBias as usize].store(bias as *const () as usize, SeqCst);
            let f: extern "win64" fn(u64, f32, f32, f32) = std::mem::transmute(look("vkCmdSetDepthBias").unwrap().1);
            f(7, 1.5, 2.5, -3.5);
            assert_eq!(*GOT.lock().unwrap(), [7.0, 1.5, 2.5, -3.5]);
            NOW[At::vkCmdPipelineBarrier as usize].store(barrier as *const () as usize, SeqCst);
            let f: extern "win64" fn(u64, u32, u32, u32, u32, u64, u32, u64, u32, u64) = std::mem::transmute(look("vkCmdPipelineBarrier").unwrap().1);
            f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
            assert_eq!(*GOT.lock().unwrap(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
        }
    }

    #[test]
    fn by_name_only_what_windows_own_has() {
        assert!(find("vkCmdDraw").is_some() && find("vkCreateWin32SurfaceKHR").is_some());
        assert!(find("vkCmdPushDescriptorSetKHR").is_none() && find("vkCreateWaylandSurfaceKHR").is_none() && find("vkNothing").is_none());
    }
}
