//! COM: how Windows' parts (and programs' own) hand each other objects. ole32's and oleaut32's base, and the way every part here makes such objects.
//!
//! An object is given out as the address of a "face": the first thing there is the address of a list of functions, and each of them gets the
//! face's address first. One object can have several faces (interfaces), each with its own id. To make one:
//!
//! ```text
//! struct Counter { n: AtomicU32 }                                     // what it keeps: shared by threads, so Sync
//! const ICounter: Guid = guid("00000000-1111-2222-3333-444444444444");
//! face! { COUNTER for Counter: [ICounter] {                           // the ids it answers to (an older and a newer one can share a list)
//!     fn Add(me, by: u32, out: *mut u32) -> Hr { *out = me.n.fetch_add(by, SeqCst) + by; OK }      // in the header's own order
//! } }                                                                 // (QueryInterface, AddRef and Release come first by themselves)
//! com::hand(Counter { n: AtomicU32::new(0) }, [&COUNTER], iid, out)  // made, and the asked face given (or NO_FACE)
//! ```
//!
//! `me` is the `Object<Counter>` and reads like a `&Counter`; `me.hold()` keeps it alive from inside (an `Own`), `me.at(0)` is its first face.
//! When the last one lets go, it's dropped, as anything in Rust is. A list without the three first functions (XAudio2's voices) begins with `bare`:
//! `face! { bare VOICE for Voice: [] { … } }`.
//!
//! In a 32 bit program all this works by itself: the lists are made for it from what the functions take. Only what an address leads to needs care: read and
//! write addresses in memory with `word` and `set_word`, and give the program nothing of ours but what's on the stack, in `Low` or from `keep`.
//!
//! The program's own objects are called with `ask!(object, number in the list, (types) -> type, values)`, and kept with `Theirs::keep(object)`.
//! A class that `CoCreateInstance` should know: one line in `ours()` below.

use std::{ops::Deref, sync::{atomic::{AtomicU32, Ordering::*}, Mutex, OnceLock}};

use crate::{facts, k32, old, pe::{self, Asked}, win::*};

pub type Hr = i32;
pub const OK: Hr = facts::S_OK;
/// "Yes, but": S_FALSE.
pub const NO: Hr = facts::S_FALSE;
pub const fn bad(n: u32) -> Hr { n as i32 }
pub const NOT_DONE: Hr = facts::E_NOTIMPL;
pub const NO_FACE: Hr = facts::E_NOINTERFACE;
pub const POINTER: Hr = facts::E_POINTER;
pub const FAIL: Hr = facts::E_FAIL;
pub const ARGUMENT: Hr = facts::E_INVALIDARG;
pub const MEMORY: Hr = facts::E_OUTOFMEMORY;
pub const NOT_FOUND: Hr = bad(0x8007_0490);
const NO_CLASS: Hr = facts::REGDB_E_CLASSNOTREG;
const NO_GROUP: Hr = facts::CLASS_E_NOAGGREGATION;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

/// An id as documentation writes it.
pub const fn guid(t: &str) -> Guid {
    let t = t.as_bytes();
    let (mut n, mut i) = (0u128, 0);
    while i < t.len() {
        let c = t[i];
        let d = match c { b'0'..=b'9' => c - b'0', b'a'..=b'f' => c - b'a' + 10, b'A'..=b'F' => c - b'A' + 10, _ => 255 };
        if d != 255 { n = n << 4 | d as u128; }
        i += 1;
    }
    Guid((n >> 96) as u32, (n >> 80) as u16, (n >> 64) as u16, (n as u64).to_be_bytes())
}
impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let b = &self.3;
        write!(f, "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}", self.0, self.1, self.2, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7])
    }
}
fn parsed(t: &str) -> Option<Guid> {
    let b = t.as_bytes();
    let right = b.len() == 38 && b.iter().enumerate().all(|(i, c)| match i { 0 => *c == b'{', 37 => *c == b'}', 9 | 14 | 19 | 24 => *c == b'-', _ => c.is_ascii_hexdigit() });
    right.then(|| guid(t))
}

pub const IUNKNOWN: Guid = guid("00000000-0000-0000-C000-000000000046");
use facts::{IID_IClassFactory as ICLASSFACTORY, IID_IMalloc as IMALLOC};

// ---- objects of ours
/// What a function takes and gives, each type's name and size: a 32 bit program is connected by that (old/mod.rs).
pub type Types = (&'static [(&'static str, usize)], &'static [(&'static str, usize)]);
pub struct Table { pub ids: &'static [Guid], pub calls: &'static [*const ()], pub types: &'static [Types], /// (for the test that holds them against Microsoft's)
    #[cfg_attr(not(test), allow(dead_code))]
    pub names: &'static [&'static str], pub low: OnceLock<usize> }
impl Table {
    /// The list as this program reads it: a 32 bit one gets one of 4 byte addresses.
    fn at(&self) -> *const *const () {
        if !old::on() { return self.calls.as_ptr() }
        *self.low.get_or_init(|| old::table(&self.calls.iter().zip(self.types).map(|(c, t)| Sig { at: *c as usize, takes: t.0, gives: t.1 }).collect::<Vec<_>>(), true)) as _
    }
}
pub const ASK: Types = (&[("usize", 8), ("usize", 8), ("*mut usize", 8)], &[("Hr", 4)]);
pub const HOLD: Types = (&[("usize", 8)], &[("u32", 4)]);
// (addresses of functions, which never change)
unsafe impl Sync for Table {}

const FACES: usize = 8;
#[repr(C)]
pub struct Face { calls: *const *const (), of: *const Head }
#[repr(C)]
pub struct Head { refs: AtomicU32, faces: [Face; FACES], tables: [Option<&'static Table>; FACES], gone: unsafe fn(*const Head) }
#[repr(C)]
pub struct Object<T> { head: Head, is: T }
unsafe impl<T: Sync + Send> Sync for Object<T> {}
impl<T> Deref for Object<T> { type Target = T; fn deref(&self) -> &T { &self.is } }
impl<T> Object<T> {
    /// The address programs know it by.
    pub fn at(&self, face: usize) -> usize { &self.head.faces[face] as *const Face as usize }
    /// Another hand on it, so it stays.
    pub fn hold(&self) -> Own<T> { self.head.refs.fetch_add(1, Relaxed); Own(self) }
}

/// One of ours, held: it lets go by itself.
pub struct Own<T>(*const Object<T>);
unsafe impl<T: Sync + Send> Send for Own<T> {}
unsafe impl<T: Sync + Send> Sync for Own<T> {}
impl<T> Deref for Own<T> { type Target = Object<T>; fn deref(&self) -> &Object<T> { unsafe { &*self.0 } } }
impl<T> Clone for Own<T> { fn clone(&self) -> Self { self.hold() } }
impl<T> Drop for Own<T> { fn drop(&mut self) { unsafe { let_go(self.0 as *const Head); } } }
impl<T> Own<T> {
    /// Given to the program: it lets go with Release.
    pub fn given(self, face: usize) -> usize { let a = self.at(face); std::mem::forget(self); a }
}

unsafe fn let_go(h: *const Head) -> u32 {
    let left = (*h).refs.fetch_sub(1, Release) - 1;
    if left == 0 { std::sync::atomic::fence(Acquire); ((*h).gone)(h); }
    left
}
unsafe fn gone<T>(h: *const Head) { std::ptr::drop_in_place(h as *mut Object<T>); libc::free(h as _); }

pub fn make<T: Sync + Send + 'static, const N: usize>(is: T, tables: [&'static Table; N]) -> Own<T> {
    const { assert!(N > 0 && N <= FACES) };
    const { assert!(align_of::<Object<T>>() <= 16) };
    let b = old::malloc(size_of::<Object<T>>()) as *mut Object<T>;
    assert!(!b.is_null());
    let o = Object { head: Head { refs: AtomicU32::new(1), faces: std::array::from_fn(|i| Face { calls: tables.get(i).map_or(std::ptr::null(), |t| t.at()), of: std::ptr::null() }), tables: std::array::from_fn(|i| tables.get(i).copied()), gone: gone::<T> }, is };
    unsafe { b.write(o); for f in &mut (*b).head.faces { f.of = b as *const Head; } }
    Own(b)
}
/// Made, and the face the program asked for given to it.
pub unsafe fn hand<T: Sync + Send + 'static, const N: usize>(is: T, tables: [&'static Table; N], iid: *const Guid, out: *mut usize) -> Hr { let o = make(is, tables); query(o.at(0) as *const Face, iid, out) }

/// The object behind what a function got first.
pub unsafe fn object<'a, T>(this: *const Face) -> &'a Object<T> { &*((*this).of as *const Object<T>) }
/// Whether an object a program hands us is one of ours with this list.
pub unsafe fn is_ours(p: usize, t: &Table) -> bool { p != 0 && word(p) == t.at() as usize }

pub unsafe extern "win64" fn query(this: *const Face, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() || iid.is_null() { return POINTER }
    *out = 0;
    let h = &*(*this).of;
    let i = if *iid == IUNKNOWN { Some(0) } else { h.tables.iter().position(|t| t.is_some_and(|t| t.ids.contains(&*iid))) };
    let Some(i) = i else { if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { eprintln!("an object was asked for {}, which it isn't", *iid); } return NO_FACE };
    h.refs.fetch_add(1, Relaxed);
    *out = &h.faces[i] as *const Face as usize;
    OK
}
pub unsafe extern "win64" fn add(this: *const Face) -> u32 { (*(*this).of).refs.fetch_add(1, Relaxed) + 1 }
pub unsafe extern "win64" fn release(this: *const Face) -> u32 { let_go((*this).of) }

macro_rules! face {
    (bare $name:ident for $t:ty: [$($id:expr),*] { $( fn $n:ident($me:ident $(, $a:ident: $ty:ty)* $(,)?) $(-> $r:ty)? $b:block )* }) => { face!(@ [] [] $name $t [$($id),*] $( fn $n($me $(, $a: $ty)*) $(-> $r)? $b )*); };
    ($name:ident for $t:ty: [$($id:expr),*] { $( fn $n:ident($me:ident $(, $a:ident: $ty:ty)* $(,)?) $(-> $r:ty)? $b:block )* }) => { face!(@ [crate::com::query as *const (), crate::com::add as *const (), crate::com::release as *const (),] [crate::com::ASK, crate::com::HOLD, crate::com::HOLD,] $name $t [$($id),*] $( fn $n($me $(, $a: $ty)*) $(-> $r)? $b )*); };
    (@ [$($first:tt)*] [$($types:tt)*] $name:ident $t:ty [$($id:expr),*] $( fn $n:ident($me:ident $(, $a:ident: $ty:ty)*) $(-> $r:ty)? $b:block )*) => {
        #[allow(non_snake_case, unused_variables)]
        pub static $name: crate::com::Table = {
            $( unsafe extern "win64" fn $n(this: *const crate::com::Face $(, $a: $ty)*) $(-> $r)? { let $me = crate::com::object::<$t>(this); $b } )*
            crate::com::Table { ids: &[$($id),*], calls: &[$($first)* $($n as *const (),)*], types: &[$($types)* $((&[("usize", 8) $(, (stringify!($ty), size_of::<$ty>()))*], &[$((stringify!($r), size_of::<$r>()))?]),)*], names: &[$(stringify!($n)),*], low: std::sync::OnceLock::new() }
        };
    };
}

// ---- objects of the program's
/// An address the program keeps: 4 bytes in a 32 bit one.
pub unsafe fn word(at: usize) -> usize { if old::on() { *(at as *const u32) as usize } else { *(at as *const usize) } }
pub unsafe fn set_word(at: usize, v: usize) { if old::on() { *(at as *mut u32) = v as u32 } else { *(at as *mut usize) = v } }
/// How long one is.
pub fn long() -> usize { if old::on() { 4 } else { 8 } }
/// One of an object's functions, to be called from here (with at most eight things of 4 bytes each, in a 32 bit program).
pub unsafe fn method(o: usize, n: usize) -> usize { old::back(word(word(o) + n * long())) }
macro_rules! ask {
    ($p:expr, $n:expr, ($($t:ty),*) $(-> $r:ty)?, $($a:expr),*) => {{
        let p: usize = $p;
        let f: unsafe extern "win64" fn(usize $(, $t)*) $(-> $r)? = std::mem::transmute(crate::com::method(p, $n));
        f(p $(, $a)*)
    }};
}
/// One of the program's objects, held.
pub struct Theirs(usize);
impl Theirs {
    pub unsafe fn keep(p: usize) -> Option<Theirs> { if p == 0 { return None } ask!(p, 1, () -> u32,); Some(Theirs(p)) }
    pub fn at(&self) -> usize { self.0 }
}
impl Clone for Theirs { fn clone(&self) -> Self { unsafe { ask!(self.0, 1, () -> u32,); } Theirs(self.0) } }
impl Drop for Theirs { fn drop(&mut self) { unsafe { ask!(self.0, 2, () -> u32,); } } }

// ---- what goes from one to the other
pub unsafe fn keep(n: usize) -> usize { k32::HeapAlloc(k32::HEAP, 0, n.max(1)) }
/// Bytes or a text in room the program gives back with CoTaskMemFree.
pub unsafe fn keep_bytes(b: &[u8]) -> usize { let p = keep(b.len()); if p != 0 { std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); } p }
pub unsafe fn keep_text(t: &str) -> usize { let mut v = w(t); v.push(0); let p = keep(v.len() * 2); if p != 0 { std::ptr::copy_nonoverlapping(v.as_ptr(), p as *mut u16, v.len()); } p }

/// A piece of memory the program reads, for as long as it's held: also a 32 bit one can reach it, which isn't sure for a Vec.
pub struct Low(usize);
impl Low {
    pub fn room(n: usize) -> Low { let p = old::malloc(n.max(1)); assert!(p != 0); unsafe { std::ptr::write_bytes(p as *mut u8, 0, n.max(1)); } Low(p) }
    pub fn bytes(b: &[u8]) -> Low { let l = Low::room(b.len()); unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), l.0 as *mut u8, b.len()); } l }
    pub fn text(t: &str) -> Low { let b: Vec<u8> = w(t).into_iter().chain([0]).flat_map(u16::to_le_bytes).collect(); Low::bytes(&b) }
    /// Addresses, as long as the program's are.
    pub fn words(v: &[usize]) -> Low { let l = Low::room(v.len() * long()); for (i, x) in v.iter().enumerate() { unsafe { set_word(l.0 + i * long(), *x); } } l }
    pub fn at(&self) -> usize { self.0 }
}
impl Drop for Low { fn drop(&mut self) { unsafe { libc::free(self.0 as _); } } }

/// A function of another part of ours or of a .dll in memory, when it's there: to be called from here.
pub fn function(dll: &str, name: &str) -> Option<usize> { pe::address(pe::handle(dll)?, &Asked::Name(name.into())).filter(|a| *a != 0).map(old::back) }
/// The ones where whoever calls takes the arguments off the stack again, in 32 bit: unlike every other function of Windows.
pub const CALLER_CLEANS: &[&str] = &["X3DAudioInitialize", "X3DAudioCalculate", "CreateFX"];
/// Where a part of a struct is in this program, by Microsoft's names for both (facts.rs). It's looked for each time: for what's rarely asked.
pub fn place(of: &str, part: &str) -> usize { facts::STRUCTS.iter().find(|s| s.0 == of).and_then(|s| s.3.iter().find(|p| p.0 == part)).map_or(0, |p| if old::on() { p.2 } else { p.1 }) }
/// The ones whose lists or structs a 32 bit program has differently and that aren't done for it.
pub const ONLY_64: &[&str] = &[];

/// The names of the ones asked for by number: what these .dlls' own libraries do. (oleaut32's as pefile lists them, MIT; dsound's from
/// elishacloud's DirectX-Wrappers, zlib; XInput's 100 and 108 from SDL, zlib; xinput1_3's 2 to 8 from
/// nefarius' DsHidMini, BSD-3-Clause, which stands in for that very .dll. What the others of its kind give the same numbers to, nobody we may read says)
pub fn numbered(dll: &str, n: u16) -> Option<&'static str> {
    let all: &[(u16, &str)] = match dll {
        "oleaut32" => &[(2, "SysAllocString"), (3, "SysReAllocString"), (4, "SysAllocStringLen"), (5, "SysReAllocStringLen"), (6, "SysFreeString"), (7, "SysStringLen"), (8, "VariantInit"), (9, "VariantClear"), (10, "VariantCopy"), (11, "VariantCopyInd"), (12, "VariantChangeType"), (15, "SafeArrayCreate"), (16, "SafeArrayDestroy"), (17, "SafeArrayGetDim"), (18, "SafeArrayGetElemsize"), (19, "SafeArrayGetUBound"), (20, "SafeArrayGetLBound"), (21, "SafeArrayLock"), (22, "SafeArrayUnlock"), (23, "SafeArrayAccessData"), (24, "SafeArrayUnaccessData"), (25, "SafeArrayGetElement"), (26, "SafeArrayPutElement"), (149, "SysStringByteLen"), (150, "SysAllocStringByteLen"), (200, "GetErrorInfo"), (201, "SetErrorInfo"), (411, "SafeArrayCreateVector")],
        "dsound" => &[(1, "DirectSoundCreate"), (2, "DirectSoundEnumerateA"), (3, "DirectSoundEnumerateW"), (6, "DirectSoundCaptureCreate"), (7, "DirectSoundCaptureEnumerateA"), (8, "DirectSoundCaptureEnumerateW"), (9, "GetDeviceID"), (11, "DirectSoundCreate8"), (12, "DirectSoundCaptureCreate8")],
        "xinput1_3" if n < 100 => &[(2, "XInputGetState"), (3, "XInputSetState"), (4, "XInputGetCapabilities"), (5, "XInputEnable"), (6, "XInputGetDSoundAudioDeviceGuids"), (7, "XInputGetBatteryInformation"), (8, "XInputGetKeystroke")],
        "xinput1_1" | "xinput1_2" | "xinput1_3" | "xinput1_4" | "xinput9_1_0" => &[(100, "XInputGetStateEx"), (108, "XInputGetCapabilitiesEx")],
        _ => &[],
    };
    all.iter().find(|x| x.0 == n).map(|x| x.1)
}

// ---- classes
pub type Maker = unsafe fn(iid: *const Guid, out: *mut usize) -> Hr;
/// The classes that are ours.
fn ours(class: &Guid) -> Option<Maker> { crate::sound::class(class).or_else(|| crate::pad::class(class)).or_else(|| crate::links::class(class)).or_else(|| crate::pick::class(class)) }

struct Factory(Maker);
face! { FACTORY for Factory: [ICLASSFACTORY] {
    fn CreateInstance(me, outer: usize, iid: *const Guid, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = 0; if outer != 0 { return NO_GROUP } (me.0)(iid, out) }
    fn LockServer(me, on: i32) -> Hr { OK }
} }

struct Registered { class: Guid, object: Theirs, number: u32, once: bool }
unsafe impl Send for Registered {}
static REGISTERED: Mutex<Vec<Registered>> = Mutex::new(Vec::new());

/// What the registry has under HKEY_CLASSES_ROOT, once there is one.
unsafe fn registry(key: &str) -> Option<String> {
    let open: extern "win64" fn(usize, *const u16, u32, u32, *mut usize) -> i32 = std::mem::transmute(function("advapi32", "RegOpenKeyExW")?);
    let read: extern "win64" fn(usize, *const u16, usize, *mut u32, *mut u8, *mut u32) -> i32 = std::mem::transmute(function("advapi32", "RegQueryValueExW")?);
    let close = function("advapi32", "RegCloseKey");
    let (mut h, name) = (0usize, Low::text(key));
    if open(0x8000_0000, name.at() as _, 0, 0x2_0019, &mut h) != 0 { return None }
    let (b, mut n, mut kind) = (Low::room(2048), 2046u32, 0u32);
    let r = read(h, std::ptr::null(), 0, &mut kind, b.at() as _, &mut n);
    if let Some(c) = close { let c: extern "win64" fn(usize) -> i32 = std::mem::transmute(c); c(h); }
    if r != 0 { return None }
    let t = wide(b.at() as _);
    if t.is_empty() { return None }
    if kind != 2 { return Some(t) }
    let (mut t, mut all) = (w(&t), vec![0u16; 2048]);
    t.push(0);
    k32::ExpandEnvironmentStringsW(t.as_ptr(), all.as_mut_ptr(), 2048);
    Some(wide(all.as_ptr()))
}

unsafe fn class_object(class: &Guid, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() || iid.is_null() { return POINTER }
    // (on our stack, where a 32 bit program can read it: our own constants are further up than it reaches)
    let own = *iid;
    let iid = &own as *const Guid;
    *out = 0;
    let mine = { let mut r = REGISTERED.lock().unwrap(); r.iter().position(|x| x.class == *class).map(|i| if r[i].once { r.remove(i).object } else { r[i].object.clone() }) };
    if let Some(o) = mine { return ask!(o.at(), 0, (*const Guid, *mut usize) -> Hr, iid, out) }
    if let Some(m) = ours(class) { return hand(Factory(m), [&FACTORY], iid, out) }
    let Some(dll) = registry(&format!("CLSID\\{class}\\InProcServer32")) else {
        if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { eprintln!("nobody has the class {class}"); }
        return NO_CLASS;
    };
    let mut path = w(dll.trim_matches('"'));
    path.push(0);
    let h = k32::LoadLibraryW(path.as_ptr());
    if h == 0 { return bad(0x8007_0000 | last_error()) }
    let Some(f) = pe::address(h, &Asked::Name("DllGetClassObject".into())).filter(|a| *a != 0).map(old::back) else { return bad(0x8004_01f9) };
    let f: extern "win64" fn(*const Guid, *const Guid, *mut usize) -> Hr = std::mem::transmute(f);
    f(class, iid, out)
}

/// The program's way to ask for a class of ours without CoCreateInstance: the same as making one.
pub unsafe fn create(class: &Guid, outer: usize, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() { return POINTER }
    let mut f = 0usize;
    let r = class_object(class, &ICLASSFACTORY, &mut f);
    if r < 0 { *out = 0; return r }
    let r = ask!(f, facts::at::IClassFactory_CreateInstance, (usize, *const Guid, *mut usize) -> Hr, outer, iid, out);
    ask!(f, 2, () -> u32,);
    r
}

// How a thread said it will use COM: 0 not at all, 1 one thread's own, 2 shared; and how often.
thread_local! { static WAY: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) }; static LAST: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

struct Malloc;
face! { MALLOC for Malloc: [IMALLOC] {
    fn Alloc(me, n: usize) -> usize { keep(n) }
    fn Realloc(me, p: usize, n: usize) -> usize { CoTaskMemRealloc(p, n) }
    fn Free(me, p: usize) { CoTaskMemFree(p) }
    fn GetSize(me, p: usize) -> usize { if p == 0 { usize::MAX } else { k32::HeapSize(k32::HEAP, 0, p) } }
    fn DidAlloc(me, p: usize) -> i32 { -1 }
    fn HeapMinimize(me) { }
} }

win! {
    fn CoInitializeEx(x: usize, how: u32) -> Hr {
        let (way, n) = WAY.get();
        let want = if how & 2 != 0 { 1 } else { 2 };
        if way != 0 && way != want { return bad(0x8001_0106) }
        WAY.set((want, n + 1));
        if n == 0 { OK } else { NO }
    }
    fn CoInitialize(x: usize) -> Hr { CoInitializeEx(x, 2) }
    fn CoUninitialize() { let (way, n) = WAY.get(); WAY.set(if n <= 1 { (0, 0) } else { (way, n - 1) }) }
    fn CoGetApartmentType(kind: *mut i32, more: *mut i32) -> Hr { let (way, _) = WAY.get(); *kind = if way == 1 { 0 } else { 1 }; *more = 0; if way == 0 { bad(0x8004_01f0) } else { OK } }
    fn CoTaskMemAlloc(n: usize) -> usize { keep(n) }
    fn CoTaskMemRealloc(p: usize, n: usize) -> usize { if p == 0 { keep(n) } else if n == 0 { CoTaskMemFree(p); 0 } else { k32::HeapReAlloc(k32::HEAP, 0, p, n) } }
    fn CoTaskMemFree(p: usize) { if p != 0 { k32::HeapFree(k32::HEAP, 0, p); } }
    fn CoGetMalloc(one: u32, out: *mut usize) -> Hr { hand(Malloc, [&MALLOC], &IMALLOC, out) }
    fn CoCreateGuid(g: *mut Guid) -> Hr {
        let mut b = [0u8; 16];
        if libc::getrandom(b.as_mut_ptr() as _, 16, 0) != 16 { return FAIL }
        (b[7], b[8]) = (b[7] & 15 | 0x40, b[8] & 0x3f | 0x80);
        *(g as *mut [u8; 16]) = b;
        OK
    }
    fn CoGetClassObject(class: *const Guid, kind: u32, server: usize, iid: *const Guid, out: *mut usize) -> Hr { class_object(&*class, iid, out) }
    fn CoCreateInstance(class: *const Guid, outer: usize, kind: u32, iid: *const Guid, out: *mut usize) -> Hr { create(&*class, outer, iid, out) }
    fn CoCreateInstanceEx(class: *const Guid, outer: usize, kind: u32, server: usize, n: u32, all: *mut u8) -> Hr {
        // (each: where the id is, where its face goes, how that one went)
        let mut first = 0;
        let r = create(&*class, outer, &IUNKNOWN, &mut first);
        let mut good = 0;
        for i in 0..n as usize {
            let (m, mut f) = (all as usize + i * 3 * long(), 0usize);
            let q = if r < 0 { r } else { ask!(first, 0, (*const Guid, *mut usize) -> Hr, word(m) as _, &mut f) };
            set_word(m + long(), f);
            *((m + 2 * long()) as *mut i32) = q;
            good += (q >= 0) as u32;
        }
        if r < 0 { return r }
        ask!(first, 2, () -> u32,);
        if good == n { OK } else if good == 0 { NO_FACE } else { 0x8_0012 }
    }
    fn CoRegisterClassObject(class: *const Guid, object: usize, kind: u32, flags: u32, number: *mut u32) -> Hr {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let Some(o) = Theirs::keep(object) else { return ARGUMENT };
        let n = NEXT.fetch_add(1, SeqCst);
        REGISTERED.lock().unwrap().push(Registered { class: *class, object: o, number: n, once: flags & 7 == 0 });
        *number = n;
        OK
    }
    fn CoRevokeClassObject(number: u32) -> Hr { let gone = { let mut r = REGISTERED.lock().unwrap(); r.iter().position(|x| x.number == number).map(|i| r.remove(i)) }; if gone.is_some() { OK } else { ARGUMENT } }
    fn CoFreeUnusedLibraries() { }
    fn CoWaitForMultipleHandles(flags: u32, ms: u32, n: u32, h: *const u8, which: *mut u32) -> Hr {
        let all: Vec<Handle> = (0..n as usize).map(|i| word(h as usize + i * long())).collect();
        let r = crate::sync::wait(&all, flags & 1 != 0, ms);
        *which = r;
        match r { 258 => bad(0x8001_0115), u32::MAX => bad(0x8007_0000 | last_error()), _ => OK }
    }
    fn StringFromGUID2(g: *const Guid, to: *mut u16, room: i32) -> i32 { if room < 39 { return 0 } put(&w(&(*g).to_string()), to, room as usize) as i32 + 1 }
    fn StringFromCLSID(g: *const Guid, out: *mut usize) -> Hr { *out = keep_text(&(*g).to_string()); if *out == 0 { MEMORY } else { OK } }
    fn StringFromIID(g: *const Guid, out: *mut usize) -> Hr { StringFromCLSID(g, out) }
    fn CLSIDFromString(t: *const u16, out: *mut Guid) -> Hr {
        *out = Guid::default();
        let t = wide(t);
        if t.is_empty() { return OK }
        if let Some(g) = parsed(&t) { *out = g; return OK }
        if t.starts_with('{') { return bad(0x8004_01f3) }
        match registry(&format!("{t}\\CLSID")).as_deref().and_then(parsed) { Some(g) => { *out = g; OK } None => bad(0x8004_01f3) }
    }
    fn CLSIDFromProgID(t: *const u16, out: *mut Guid) -> Hr { let r = CLSIDFromString(t, out); if r < 0 { NO_CLASS } else { r } }
    fn IIDFromString(t: *const u16, out: *mut Guid) -> Hr { *out = Guid::default(); if t.is_null() { return OK } match parsed(&wide(t)) { Some(g) => { *out = g; OK } None => bad(0x8007_0057) } }
    fn IsEqualGUID(a: *const Guid, b: *const Guid) -> i32 { (*a == *b) as i32 }
    fn SetErrorInfo(x: u32, e: usize) -> Hr { if e != 0 { ask!(e, 1, () -> u32,); } let was = LAST.replace(e); if was != 0 { ask!(was, 2, () -> u32,); } OK }
    fn GetErrorInfo(x: u32, out: *mut usize) -> Hr { *out = LAST.replace(0); if *out == 0 { NO } else { OK } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How a thing of ours travels, as facts.rs writes it: p an address, f a number with a point, 4 or 8 bytes.
    fn travels(t: &(&str, usize)) -> char { match t { ("f32", _) => 'f', ("u64" | "i64" | "f64", _) => '8', (_, 8) => 'p', _ => '4' } }

    /// Every list of functions a program gets is the one Microsoft writes down: the same functions in the same order, taking and giving the same.
    #[test]
    fn our_objects_are_what_microsoft_says_they_are() {
        let same = |name: &str, t: &Table, f: &[(&str, &str, &str)]| {
            let first = t.types.len() - t.names.len();
            for (i, (n, takes, gives)) in f.iter().enumerate() {
                let (a, b) = t.types[first + i];
                let (a, b): (String, String) = (a[1..].iter().map(travels).collect(), b.iter().map(travels).collect());
                assert_eq!((t.names[i], a.as_str(), b.as_str()), (*n, *takes, *gives), "{name}'s function {i}");
            }
        };
        let mut seen = 0;
        for (names, t) in [(&[][..], &FACTORY), (&[][..], &MALLOC)].into_iter().chain(crate::sound::tables()).chain(crate::pad::tables()).chain(crate::links::tables()) {
            let mut all = 0;
            for id in t.ids {
                let Some(f) = facts::INTERFACES.iter().find(|f| f.1 == *id) else { assert!(crate::sound::OLD.contains(id), "{id} is no interface we know"); continue };
                same(f.0, t, f.2);
                all = all.max(f.2.len());
            }
            for n in names { let f = facts::INTERFACES.iter().find(|f| f.0 == *n).unwrap(); same(n, t, f.2); all = all.max(f.2.len()); }
            assert_eq!(all, t.names.len(), "{:?} has more than Microsoft's", t.names);
            seen += 1;
        }
        assert!(seen > 35);
    }

    /// And so are the structs, where we read and write them by hand: each part's place in a 64 and in a 32 bit program.
    #[test]
    fn our_structs_are_where_microsoft_has_them() {
        let at = |s: &str, p: &str| { let f = facts::STRUCTS.iter().find(|f| f.0 == s).unwrap(); let x = f.3.iter().find(|x| x.0 == p).unwrap(); (x.1, x.2) };
        let long = |s: &str| { let f = facts::STRUCTS.iter().find(|f| f.0 == s).unwrap(); (f.1, f.2) };
        let both = |n| (n, n);
        for (s, p, want) in [
            ("WAVEFORMATEX", "nSamplesPerSec", both(4)), ("WAVEFORMATEX", "nBlockAlign", both(12)), ("WAVEFORMATEX", "wBitsPerSample", both(14)), ("WAVEFORMATEX", "cbSize", both(16)),
            ("WAVEFORMATEXTENSIBLE", "dwChannelMask", both(20)), ("WAVEFORMATEXTENSIBLE", "SubFormat", both(24)),
            ("WAVEHDR", "dwBufferLength", (8, 4)), ("WAVEHDR", "dwBytesRecorded", (12, 8)), ("WAVEHDR", "dwFlags", (24, 16)), ("WAVEHDR", "dwLoops", (28, 20)),
            ("WAVEOUTCAPSW", "szPname", both(8)), ("WAVEOUTCAPSW", "dwFormats", both(72)), ("WAVEOUTCAPSW", "wChannels", both(76)), ("WAVEOUTCAPSW", "dwSupport", both(80)), ("WAVEOUTCAPSA", "dwFormats", both(40)),
            ("WAVEINCAPSW", "dwFormats", both(72)), ("MMTIME", "u", both(4)),
            ("DSBUFFERDESC", "dwBufferBytes", both(8)), ("DSBUFFERDESC", "lpwfxFormat", both(16)), ("DSCBUFFERDESC", "lpwfxFormat", both(16)), ("DSBPOSITIONNOTIFY", "hEventNotify", (8, 4)),
            ("DS3DBUFFER", "vVelocity", both(16)), ("DS3DBUFFER", "dwInsideConeAngle", both(28)), ("DS3DBUFFER", "vConeOrientation", both(36)), ("DS3DBUFFER", "lConeOutsideVolume", both(48)), ("DS3DBUFFER", "flMinDistance", both(52)), ("DS3DBUFFER", "dwMode", both(60)),
            ("DS3DLISTENER", "vOrientFront", both(28)), ("DS3DLISTENER", "vOrientTop", both(40)), ("DS3DLISTENER", "flDistanceFactor", both(52)), ("DS3DLISTENER", "flRolloffFactor", both(56)), ("DS3DLISTENER", "flDopplerFactor", both(60)),
            ("XAUDIO2_VOICE_SENDS", "pSends", both(4)), ("XAUDIO2_SEND_DESCRIPTOR", "pOutputVoice", both(4)), ("XAUDIO2_EFFECT_CHAIN", "pEffectDescriptors", both(4)), ("XAUDIO2_EFFECT_DESCRIPTOR", "InitialState", (8, 4)), ("XAUDIO2_EFFECT_DESCRIPTOR", "OutputChannels", (12, 8)),
            ("DIDEVICEOBJECTINSTANCEW", "guidType", both(4)), ("DIDEVICEOBJECTINSTANCEW", "dwOfs", both(20)), ("DIDEVICEOBJECTINSTANCEW", "dwType", both(24)), ("DIDEVICEOBJECTINSTANCEW", "dwFlags", both(28)), ("DIDEVICEOBJECTINSTANCEW", "tszName", both(32)),
            ("DIDEVICEINSTANCEW", "guidProduct", both(20)), ("DIDEVICEINSTANCEW", "dwDevType", both(36)), ("DIDEVICEINSTANCEW", "tszInstanceName", both(40)), ("DIDEVICEINSTANCEW", "tszProductName", both(560)), ("DIDEVICEINSTANCEW", "wUsagePage", both(1096)), ("DIDEVICEINSTANCEA", "wUsagePage", both(576)),
            ("DIDEVCAPS", "dwDevType", both(8)), ("DIDEVCAPS", "dwAxes", both(12)), ("DIDEVCAPS", "dwPOVs", both(20)),
            ("DIDATAFORMAT", "dwFlags", both(8)), ("DIDATAFORMAT", "dwDataSize", both(12)), ("DIDATAFORMAT", "dwNumObjs", both(16)), ("DIDATAFORMAT", "rgodf", (24, 20)),
            ("DIOBJECTDATAFORMAT", "dwOfs", (8, 4)), ("DIOBJECTDATAFORMAT", "dwType", (12, 8)), ("DIDEVICEOBJECTDATA", "dwSequence", both(12)), ("DIDEVICEOBJECTDATA", "uAppData", both(16)),
            ("DIPROPHEADER", "dwObj", both(8)), ("DIPROPHEADER", "dwHow", both(12)), ("DIPROPDWORD", "dwData", both(16)), ("DIPROPRANGE", "lMax", both(20)), ("DIPROPPOINTER", "uData", both(16)),
            ("XINPUT_STATE", "Gamepad", both(4)), ("XINPUT_GAMEPAD", "bLeftTrigger", both(2)), ("XINPUT_GAMEPAD", "sThumbLX", both(4)), ("XINPUT_GAMEPAD", "sThumbRY", both(10)), ("XINPUT_CAPABILITIES", "Flags", both(2)), ("XINPUT_CAPABILITIES", "Gamepad", both(4)), ("XINPUT_CAPABILITIES", "Vibration", both(16)),
            ("XINPUT_KEYSTROKE", "Flags", both(4)), ("XINPUT_KEYSTROKE", "UserIndex", both(6)), ("SAFEARRAY", "cbElements", both(4)), ("SAFEARRAY", "cLocks", both(8)), ("SAFEARRAY", "pvData", (16, 12)), ("SAFEARRAY", "rgsabound", (24, 16)), ("SAFEARRAYBOUND", "lLbound", both(4)),
            ("MULTI_QI", "pItf", (8, 4)), ("MULTI_QI", "hr", (16, 8)), ("AUDIO_VOLUME_NOTIFICATION_DATA", "fMasterVolume", both(20)), ("AUDIO_VOLUME_NOTIFICATION_DATA", "afChannelVolumes", both(28)), ("AudioClientProperties", "bIsOffload", both(4)),
        ] { assert_eq!(at(s, p), want, "{s}.{p}"); }
        for (s, want) in [
            ("WAVEFORMATEX", both(18)), ("WAVEFORMATEXTENSIBLE", both(40)), ("WAVEOUTCAPSW", both(84)), ("WAVEOUTCAPSA", both(52)), ("WAVEINCAPSW", both(80)), ("DSBUFFERDESC", (40, 36)), ("DSCAPS", both(96)), ("DSBCAPS", both(20)), ("DSCCAPS", both(16)), ("DSCBCAPS", both(16)),
            ("DSBPOSITIONNOTIFY", (16, 8)), ("DS3DBUFFER", both(64)), ("DS3DLISTENER", both(64)), ("XAUDIO2_VOICE_DETAILS", both(16)), ("XAUDIO2_SEND_DESCRIPTOR", (12, 8)), ("XAUDIO2_EFFECT_DESCRIPTOR", (16, 12)),
            ("DIDEVICEOBJECTINSTANCEW", both(576)), ("DIDEVICEOBJECTINSTANCEA", both(316)), ("DIDEVICEOBJECTINSTANCE_DX3W", both(552)), ("DIDEVICEOBJECTINSTANCE_DX3A", both(292)), ("DIDEVICEINSTANCEW", both(1100)), ("DIDEVICEINSTANCEA", both(580)), ("DIDEVICEINSTANCE_DX3W", both(1080)),
            ("DIDEVICEINSTANCE_DX3A", both(560)), ("DIDEVCAPS", both(44)), ("DIDEVCAPS_DX3", both(24)), ("DIDATAFORMAT", (32, 24)), ("DIOBJECTDATAFORMAT", (24, 16)), ("DIDEVICEOBJECTDATA", (24, 20)), ("XINPUT_STATE", both(16)), ("XINPUT_CAPABILITIES", both(20)), ("XINPUT_KEYSTROKE", both(8)),
            ("XINPUT_BATTERY_INFORMATION", both(2)), ("MULTI_QI", (24, 12)), ("JOYINFO", both(16)), ("JOYINFOEX", both(52)),
        ] { assert_eq!(long(s), want, "{s}"); }
    }

    #[test]
    fn an_id_reads_and_writes_the_same() {
        let t = "{BCDE0395-E52F-467C-8E3D-C4579291692E}";
        let g = parsed(t).unwrap();
        assert_eq!(g, Guid(0xbcde0395, 0xe52f, 0x467c, [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e]));
        assert_eq!(g.to_string(), t);
        assert!(parsed("{BCDE0395-E52F-467C-8E3D-C4579291692E").is_none() && parsed("").is_none() && parsed("{BCDE0395-E52F-467C-8E3D-C4579291692G}").is_none());
    }

    #[test]
    fn an_object_has_its_faces_and_goes_when_nobody_holds_it() {
        static LEFT: AtomicU32 = AtomicU32::new(0);
        struct T(u32);
        impl Drop for T { fn drop(&mut self) { LEFT.fetch_add(1, SeqCst); } }
        const A: Guid = guid("00000000-0000-0000-0000-00000000000a");
        const B: Guid = guid("00000000-0000-0000-0000-00000000000b");
        face! { FA for T: [A] { fn Get(me, by: u32) -> u32 { me.0 * by } } }
        face! { FB for T: [B] { fn Other(me) -> u32 { me.0 + 1 } } }
        unsafe {
            let (mut a, mut b, mut u, mut x) = (0, 0, 0, 5);
            assert_eq!(hand(T(7), [&FA, &FB], &A, &mut a), OK);
            assert_eq!(ask!(a, 3, (u32) -> u32, 6), 42);
            assert_eq!(ask!(a, 0, (*const Guid, *mut usize) -> Hr, &B, &mut b), OK);
            assert_eq!(ask!(b, 3, () -> u32,), 8);
            assert_eq!(ask!(b, 0, (*const Guid, *mut usize) -> Hr, &IUNKNOWN, &mut u), OK);
            assert_eq!(u, a);
            assert_eq!(ask!(a, 0, (*const Guid, *mut usize) -> Hr, &IMALLOC, &mut x), NO_FACE);
            assert_eq!(x, 0);
            assert_eq!((ask!(u, 2, () -> u32,), ask!(a, 2, () -> u32,), LEFT.load(SeqCst)), (2, 1, 0));
            assert_eq!((ask!(b, 2, () -> u32,), LEFT.load(SeqCst)), (0, 1));
        }
    }
}
