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
//! The program's own objects are called with `ask!(object, number in the list, (types) -> type, values)`, and kept with `Theirs::keep(object)`.
//! A class that `CoCreateInstance` should know: one line in `ours()` below.

use std::{ops::Deref, sync::{atomic::{AtomicU32, Ordering::*}, Mutex}};

use crate::{k32, pe::{self, Asked}, win::*};

pub type Hr = i32;
pub const OK: Hr = 0;
/// "Yes, but": S_FALSE.
pub const NO: Hr = 1;
pub const fn bad(n: u32) -> Hr { n as i32 }
pub const NOT_DONE: Hr = bad(0x8000_4001);
pub const NO_FACE: Hr = bad(0x8000_4002);
pub const POINTER: Hr = bad(0x8000_4003);
pub const FAIL: Hr = bad(0x8000_4005);
pub const ARGUMENT: Hr = bad(0x8007_0057);
pub const MEMORY: Hr = bad(0x8007_000e);
pub const NOT_FOUND: Hr = bad(0x8007_0490);
const NO_CLASS: Hr = bad(0x8004_0154);
const NO_GROUP: Hr = bad(0x8004_0110);      // (CLASS_E_NOAGGREGATION)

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
const ICLASSFACTORY: Guid = guid("00000001-0000-0000-C000-000000000046");
const IMALLOC: Guid = guid("00000002-0000-0000-C000-000000000046");

// ---- objects of ours
pub struct Table { pub ids: &'static [Guid], pub calls: &'static [*const ()] }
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
unsafe fn gone<T>(h: *const Head) { drop(Box::from_raw(h as *mut Object<T>)); }

pub fn make<T: Sync + Send + 'static, const N: usize>(is: T, tables: [&'static Table; N]) -> Own<T> {
    const { assert!(N > 0 && N <= FACES) };
    let b = Box::into_raw(Box::new(Object { head: Head { refs: AtomicU32::new(1), faces: std::array::from_fn(|i| Face { calls: tables.get(i).map_or(std::ptr::null(), |t| t.calls.as_ptr()), of: std::ptr::null() }), tables: std::array::from_fn(|i| tables.get(i).copied()), gone: gone::<T> }, is }));
    unsafe { for f in &mut (*b).head.faces { f.of = b as *const Head; } }
    Own(b)
}
/// Made, and the face the program asked for given to it.
pub unsafe fn hand<T: Sync + Send + 'static, const N: usize>(is: T, tables: [&'static Table; N], iid: *const Guid, out: *mut usize) -> Hr { let o = make(is, tables); query(o.at(0) as *const Face, iid, out) }

/// The object behind what a function got first.
pub unsafe fn object<'a, T>(this: *const Face) -> &'a Object<T> { &*((*this).of as *const Object<T>) }
/// Whether an object a program hands us is one of ours with this list.
pub unsafe fn is_ours(p: usize, t: &Table) -> bool { p != 0 && *(p as *const usize) == t.calls.as_ptr() as usize }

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
    (bare $name:ident for $t:ty: [$($id:expr),*] { $( fn $n:ident($me:ident $(, $a:ident: $ty:ty)* $(,)?) $(-> $r:ty)? $b:block )* }) => { face!(@ [] $name $t [$($id),*] $( fn $n($me $(, $a: $ty)*) $(-> $r)? $b )*); };
    ($name:ident for $t:ty: [$($id:expr),*] { $( fn $n:ident($me:ident $(, $a:ident: $ty:ty)* $(,)?) $(-> $r:ty)? $b:block )* }) => { face!(@ [crate::com::query as *const (), crate::com::add as *const (), crate::com::release as *const (),] $name $t [$($id),*] $( fn $n($me $(, $a: $ty)*) $(-> $r)? $b )*); };
    (@ [$($first:tt)*] $name:ident $t:ty [$($id:expr),*] $( fn $n:ident($me:ident $(, $a:ident: $ty:ty)*) $(-> $r:ty)? $b:block )*) => {
        #[allow(non_snake_case, unused_variables)]
        pub static $name: crate::com::Table = {
            $( unsafe extern "win64" fn $n(this: *const crate::com::Face $(, $a: $ty)*) $(-> $r)? { let $me = crate::com::object::<$t>(this); $b } )*
            crate::com::Table { ids: &[$($id),*], calls: &[$($first)* $($n as *const (),)*] }
        };
    };
}

// ---- objects of the program's
macro_rules! ask {
    ($p:expr, $n:expr, ($($t:ty),*) $(-> $r:ty)?, $($a:expr),*) => {{
        let p: usize = $p;
        let f: unsafe extern "win64" fn(usize $(, $t)*) $(-> $r)? = std::mem::transmute(*(*(p as *const *const usize)).add($n));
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

/// A function of another part of ours or of a .dll in memory, when it's there.
pub fn function(dll: &str, name: &str) -> Option<usize> { pe::address(pe::handle(dll)?, &Asked::Name(name.into())).filter(|a| *a != 0) }

/// The names of the ones asked for by number: what these .dlls' own libraries do.
pub fn numbered(dll: &str, n: u16) -> Option<&'static str> {
    let all: &[(u16, &str)] = match dll {
        "oleaut32" => &[(2, "SysAllocString"), (3, "SysReAllocString"), (4, "SysAllocStringLen"), (5, "SysReAllocStringLen"), (6, "SysFreeString"), (7, "SysStringLen"), (8, "VariantInit"), (9, "VariantClear"), (10, "VariantCopy"), (11, "VariantCopyInd"), (12, "VariantChangeType"), (15, "SafeArrayCreate"), (16, "SafeArrayDestroy"), (17, "SafeArrayGetDim"), (18, "SafeArrayGetElemsize"), (19, "SafeArrayGetUBound"), (20, "SafeArrayGetLBound"), (21, "SafeArrayLock"), (22, "SafeArrayUnlock"), (23, "SafeArrayAccessData"), (24, "SafeArrayUnaccessData"), (25, "SafeArrayGetElement"), (26, "SafeArrayPutElement"), (149, "SysStringByteLen"), (150, "SysAllocStringByteLen"), (200, "GetErrorInfo"), (201, "SetErrorInfo"), (411, "SafeArrayCreateVector")],
        "dsound" => &[(1, "DirectSoundCreate"), (2, "DirectSoundEnumerateA"), (3, "DirectSoundEnumerateW"), (6, "DirectSoundCaptureCreate"), (7, "DirectSoundCaptureEnumerateA"), (8, "DirectSoundCaptureEnumerateW"), (9, "GetDeviceID"), (11, "DirectSoundCreate8"), (12, "DirectSoundCaptureCreate8")],
        "xinput1_1" | "xinput1_2" | "xinput1_3" | "xinput1_4" | "xinput9_1_0" => &[(2, "XInputGetState"), (3, "XInputSetState"), (4, "XInputGetCapabilities"), (5, "XInputEnable"), (6, "XInputGetDSoundAudioDeviceGuids"), (7, "XInputGetBatteryInformation"), (8, "XInputGetKeystroke"), (10, "XInputGetAudioDeviceIds"), (100, "XInputGetStateEx"), (108, "XInputGetCapabilitiesEx")],
        _ => &[],
    };
    all.iter().find(|x| x.0 == n).map(|x| x.1)
}

// ---- classes
pub type Maker = unsafe fn(iid: *const Guid, out: *mut usize) -> Hr;
/// The classes that are ours.
fn ours(class: &Guid) -> Option<Maker> { crate::sound::class(class).or_else(|| crate::pad::class(class)) }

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
    let (mut h, mut name) = (0usize, w(key));
    name.push(0);
    if open(0x8000_0000, name.as_ptr(), 0, 0x2_0019, &mut h) != 0 { return None }
    let (mut b, mut n, mut kind) = (vec![0u16; 1024], 2046u32, 0u32);
    let r = read(h, std::ptr::null(), 0, &mut kind, b.as_mut_ptr() as _, &mut n);
    if let Some(c) = close { let c: extern "win64" fn(usize) -> i32 = std::mem::transmute(c); c(h); }
    if r != 0 { return None }
    let t = wide(b.as_ptr());
    if t.is_empty() { return None }
    if kind != 2 { return Some(t) }
    let (mut t, mut all) = (w(&t), vec![0u16; 2048]);
    t.push(0);
    k32::ExpandEnvironmentStringsW(t.as_ptr(), all.as_mut_ptr(), 2048);
    Some(wide(all.as_ptr()))
}

unsafe fn class_object(class: &Guid, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() { return POINTER }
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
    let Some(f) = pe::address(h, &Asked::Name("DllGetClassObject".into())).filter(|a| *a != 0) else { return bad(0x8004_01f9) };
    let f: extern "win64" fn(*const Guid, *const Guid, *mut usize) -> Hr = std::mem::transmute(f);
    f(class, iid, out)
}

/// The program's way to ask for a class of ours without CoCreateInstance: the same as making one.
pub unsafe fn create(class: &Guid, outer: usize, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() { return POINTER }
    let mut f = 0usize;
    let r = class_object(class, &ICLASSFACTORY, &mut f);
    if r < 0 { *out = 0; return r }
    let r = ask!(f, 3, (usize, *const Guid, *mut usize) -> Hr, outer, iid, out);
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

// ---- texts that know their length (BSTR: it's in the 4 bytes before, in bytes) and values of any kind (VARIANT: its kind, and 8 bytes on what it is)
unsafe fn text(from: *const u8, n: usize) -> usize {
    let p = k32::HeapAlloc(k32::HEAP, 0, n + 16 + 2);
    if p == 0 { return 0 }
    *((p + 12) as *mut u32) = n as u32;
    if from.is_null() { std::ptr::write_bytes((p + 16) as *mut u8, 0, n); } else { std::ptr::copy_nonoverlapping(from, (p + 16) as *mut u8, n); }
    ((p + 16 + n) as *mut u16).write_unaligned(0);
    p + 16
}
unsafe fn bytes(t: usize) -> usize { if t == 0 { 0 } else { *((t - 4) as *const u32) as usize } }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Variant { pub kind: u16, pub rest: [u16; 3], pub value: usize, pub more: usize }
mod vt { pub const I2: u16 = 2; pub const I4: u16 = 3; pub const R4: u16 = 4; pub const R8: u16 = 5; pub const BSTR: u16 = 8; pub const DISPATCH: u16 = 9; pub const ERROR: u16 = 10; pub const BOOL: u16 = 11; pub const VARIANT: u16 = 12; pub const UNKNOWN: u16 = 13; pub const ARRAY: u16 = 0x2000; pub const BYREF: u16 = 0x4000; }
const WRONG_KIND: Hr = bad(0x8002_0008);
const CANT_BE: Hr = bad(0x8002_0005);
fn plain(kind: u16) -> bool { matches!(kind, 0..=7 | 10 | 11 | 14 | 16..=23) }
unsafe fn empty(v: *mut Variant) -> Hr {
    let k = (*v).kind;
    if k & vt::BYREF != 0 || plain(k) {}
    else if k & vt::ARRAY != 0 { let r = SafeArrayDestroy((*v).value as _); if r != 0 { return r } }
    else if k == vt::BSTR { SysFreeString((*v).value); }
    else if k == vt::UNKNOWN || k == vt::DISPATCH { if (*v).value != 0 { ask!((*v).value, 2, () -> u32,); } }
    else { return WRONG_KIND }
    (*v).kind = 0;
    OK
}
unsafe fn copied(v: &Variant) -> Result<Variant, Hr> {
    let (k, mut n) = (v.kind, *v);
    if k & vt::BYREF != 0 || plain(k) {}
    else if k & vt::ARRAY != 0 { n.value = array_copy(v.value as _)? as usize; }
    else if k == vt::BSTR { n.value = if v.value == 0 { 0 } else { text(v.value as _, bytes(v.value)) }; }
    else if k == vt::UNKNOWN || k == vt::DISPATCH { if v.value != 0 { ask!(v.value, 1, () -> u32,); } }
    else { return Err(WRONG_KIND) }
    Ok(n)
}
enum Is { Whole(i128), Broken(f64), Text(String), Truth(bool) }
unsafe fn read(v: &Variant) -> Option<Is> {
    let n = v.value;
    Some(match v.kind { 0 => Is::Whole(0), vt::I2 => Is::Whole(n as i16 as i128), vt::I4 | vt::ERROR | 22 => Is::Whole(n as i32 as i128), vt::R4 => Is::Broken(f32::from_bits(n as u32) as f64), vt::R8 => Is::Broken(f64::from_bits(n as u64)), vt::BSTR => Is::Text(String::from_utf16_lossy(std::slice::from_raw_parts(if n == 0 { 2 as *const u16 } else { n as _ }, bytes(n) / 2))), vt::BOOL => Is::Truth(n as i16 != 0), 16 => Is::Whole(n as i8 as i128), 17 => Is::Whole(n as u8 as i128), 18 => Is::Whole(n as u16 as i128), 19 | 23 => Is::Whole(n as u32 as i128), 20 => Is::Whole(n as i64 as i128), 21 => Is::Whole(n as u64 as i128), _ => return None })
}
/// Half goes to the even one, as COM rounds.
fn whole(f: f64) -> i128 { f.round_ties_even() as i128 }
unsafe fn turned(v: &Variant, kind: u16, flags: u16) -> Result<Variant, Hr> {
    if v.kind == kind { return copied(v) }
    let mut out = Variant { kind, rest: [0; 3], value: 0, more: 0 };
    let Some(is) = read(v) else { return Err(CANT_BE) };
    let number = |is: &Is| match is { Is::Whole(n) => Some(*n as f64), Is::Broken(f) => Some(*f), Is::Truth(b) => Some(if *b { -1.0 } else { 0.0 }), Is::Text(t) => t.trim().parse().ok() };
    let exact = |is: &Is| match is { Is::Whole(n) => Some(*n), Is::Text(t) => t.trim().parse().ok().or_else(|| t.trim().parse().ok().map(whole)), i => number(i).map(whole) };
    let fits = |lo: i128, hi: i128| -> Result<usize, Hr> { let n = exact(&is).ok_or(CANT_BE)?; if n < lo || n > hi { Err(bad(0x8002_000a)) } else { Ok(n as usize) } };
    out.value = match kind {
        vt::I2 => fits(i16::MIN as _, i16::MAX as _)?, vt::I4 | 22 => fits(i32::MIN as _, i32::MAX as _)?, 16 => fits(-128, 127)?, 17 => fits(0, 255)?, 18 => fits(0, 65535)?, 19 | 23 => fits(0, u32::MAX as _)?, 20 => fits(i64::MIN as _, i64::MAX as _)?, 21 => fits(0, u64::MAX as _)?,
        vt::R4 => (number(&is).ok_or(CANT_BE)? as f32).to_bits() as usize,
        vt::R8 => number(&is).ok_or(CANT_BE)?.to_bits() as usize,
        vt::BOOL => { let b = match &is { Is::Text(t) if t.trim().eq_ignore_ascii_case("true") => true, Is::Text(t) if t.trim().eq_ignore_ascii_case("false") => false, i => number(i).ok_or(CANT_BE)? != 0.0 }; if b { 0xffff } else { 0 } }
        vt::BSTR => { let t = match &is { Is::Whole(n) => n.to_string(), Is::Broken(f) => f.to_string(), Is::Truth(b) => if flags & 2 != 0 { if *b { "True" } else { "False" }.into() } else if *b { "-1".into() } else { "0".into() }, Is::Text(t) => t.clone() }; if v.kind == 0 { text(std::ptr::null(), 0) } else { let t = w(&t); text(t.as_ptr() as _, t.len() * 2) } }
        _ => return Err(CANT_BE),
    };
    Ok(out)
}

/// How many things an array has in one direction, and the number of the first.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Bound(u32, i32);
/// SAFEARRAY: 16 bytes before it we keep what kind is in it, as Windows does.
#[repr(C)]
pub struct Array { dims: u16, flags: u16, each: u32, locks: u32, data: usize, bounds: [Bound; 1] }
unsafe fn bounds(a: *const Array) -> &'static [Bound] { std::slice::from_raw_parts((*a).bounds.as_ptr(), (*a).dims as usize) }
unsafe fn many(a: *const Array) -> usize { bounds(a).iter().map(|b| b.0 as usize).product() }
unsafe fn array_kind(a: *const Array) -> u16 { *((a as usize - 4) as *const u32) as u16 }
unsafe fn array(kind: u16, b: &[Bound]) -> *mut Array {
    let each = match kind { 16 | 17 => 1, 2 | 11 | 18 => 2, 3 | 4 | 10 | 19 | 22 | 23 => 4, 5 | 6 | 7 | 8 | 9 | 13 | 20 | 21 => 8, 14 => 16, 12 => 24, _ => return std::ptr::null_mut() };
    if b.is_empty() || b.len() > 60 { return std::ptr::null_mut() }
    let Some(all) = b.iter().try_fold(each as usize, |n, b| n.checked_mul(b.0 as usize)) else { return std::ptr::null_mut() };
    let data = k32::HeapAlloc(k32::HEAP, 8, all.max(1));
    if data == 0 { return std::ptr::null_mut() }
    let a = (k32::HeapAlloc(k32::HEAP, 8, 16 + size_of::<Array>() + b.len() * 8) + 16) as *mut Array;
    *((a as usize - 4) as *mut u32) = kind as u32;
    ((*a).dims, (*a).each, (*a).data) = (b.len() as u16, each, data);
    (*a).flags = 0x80 | match kind { vt::BSTR => 0x100, vt::UNKNOWN => 0x200, vt::DISPATCH => 0x400, vt::VARIANT => 0x800, _ => 0 };
    std::ptr::copy_nonoverlapping(b.as_ptr(), (*a).bounds.as_mut_ptr(), b.len());
    a
}
/// One thing of an array, as the value it is.
unsafe fn one_copy(kind: u16, from: usize, to: usize) -> Hr {
    match kind {
        vt::VARIANT => match copied(&*(from as *const Variant)) { Ok(v) => *(to as *mut Variant) = v, Err(e) => return e },
        vt::BSTR => { let t = *(from as *const usize); *(to as *mut usize) = if t == 0 { 0 } else { text(t as _, bytes(t)) }; }
        _ => { let o = *(from as *const usize); if o != 0 { ask!(o, 1, () -> u32,); } *(to as *mut usize) = o; }
    }
    OK
}
unsafe fn one_gone(kind: u16, at: usize) {
    match kind { vt::VARIANT => { empty(at as _); } vt::BSTR => SysFreeString(*(at as *const usize)), _ => { let o = *(at as *const usize); if o != 0 { ask!(o, 2, () -> u32,); } } }
}
fn held(kind: u16) -> bool { matches!(kind, vt::BSTR | vt::UNKNOWN | vt::DISPATCH | vt::VARIANT) }
unsafe fn array_copy(a: *const Array) -> Result<*mut Array, Hr> {
    if a.is_null() { return Ok(std::ptr::null_mut()) }
    let (kind, each) = (array_kind(a), (*a).each as usize);
    let n = array(kind, bounds(a));
    if n.is_null() { return Err(MEMORY) }
    if held(kind) { for i in 0..many(a) { one_copy(kind, (*a).data + i * each, (*n).data + i * each); } } else { std::ptr::copy_nonoverlapping((*a).data as *const u8, (*n).data as *mut u8, many(a) * each); }
    Ok(n)
}
unsafe fn place(a: *const Array, at: *const i32) -> Option<usize> {
    // (the last dimension is kept first, and the program's list is the other way round)
    let (b, mut i, mut by) = (bounds(a), 0usize, 1usize);
    for d in 0..b.len() {
        let Bound(n, low) = b[b.len() - 1 - d];
        let x = (*at.add(d) as i64 - low as i64) as usize;
        if x >= n as usize { return None }
        i += x * by;
        by *= n as usize;
    }
    Some((*a).data + i * (*a).each as usize)
}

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
    fn CoCreateInstanceEx(class: *const Guid, outer: usize, kind: u32, server: usize, n: u32, all: *mut [usize; 3]) -> Hr {
        // (each: the id, where its face goes, how that one went)
        let mut first = 0;
        let r = create(&*class, outer, &IUNKNOWN, &mut first);
        let mut good = 0;
        for i in 0..n as usize { let m = &mut *all.add(i); m[1] = 0; let q = if r < 0 { r } else { ask!(first, 0, (*const Guid, *mut usize) -> Hr, m[0] as _, &mut m[1]) }; *(&mut m[2] as *mut usize as *mut i32) = q; good += (q >= 0) as u32; }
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
    fn CoWaitForMultipleHandles(flags: u32, ms: u32, n: u32, h: *const Handle, which: *mut u32) -> Hr {
        let r = crate::sync::WaitForMultipleObjects(n, h, (flags & 1) as i32, ms);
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
    fn PropVariantClear(p: *mut Variant) -> Hr {
        if p.is_null() { return OK }
        let k = (*p).kind;
        let list = |f: &dyn Fn(usize)| { let (n, at) = ((*p).value as u32 as usize, (*p).more); for i in 0..n { f(at + i * 8); } CoTaskMemFree(at); };
        match k {
            30 | 31 | 72 => CoTaskMemFree((*p).value),
            65 | 70 => CoTaskMemFree((*p).more),
            66..=69 => { if (*p).value != 0 { ask!((*p).value, 2, () -> u32,); } }
            k if k & 0x1000 != 0 => match k & 0xfff { 30 | 31 => list(&|a| CoTaskMemFree(*(a as *const usize))), 8 => list(&|a| SysFreeString(*(a as *const usize))), k if plain(k) || k == 64 || k == 72 => CoTaskMemFree((*p).more), _ => return bad(0x8003_0057) },
            64 => {}
            _ => { let r = empty(p); if r < 0 { return bad(0x8003_0057) } }
        }
        std::ptr::write_bytes(p, 0, 1);
        OK
    }
    fn PropVariantCopy(to: *mut Variant, from: *const Variant) -> Hr {
        let mut n = *from;
        match n.kind {
            64 => {}
            31 => n.value = keep_text(&wide(n.value as _)),
            30 => { let t = narrow(n.value as _); let mut b = t.into_bytes(); b.push(0); n.value = keep_bytes(&b); }
            72 => n.value = keep_bytes(std::slice::from_raw_parts(n.value as *const u8, 16)),
            65 => n.more = keep_bytes(std::slice::from_raw_parts(n.more as *const u8, n.value as u32 as usize)),
            _ => match copied(&n) { Ok(v) => n = v, Err(_) => return bad(0x8003_0057) },
        }
        *to = n;
        OK
    }

    fn SysAllocString(t: *const u16) -> usize { if t.is_null() { 0 } else { text(t as _, k32::lstrlenW(t) as usize * 2) } }
    fn SysAllocStringLen(t: *const u16, n: u32) -> usize { text(t as _, n as usize * 2) }
    fn SysAllocStringByteLen(t: *const u8, n: u32) -> usize { text(t, n as usize) }
    fn SysFreeString(t: usize) { if t != 0 { k32::HeapFree(k32::HEAP, 0, t - 16); } }
    fn SysStringLen(t: usize) -> u32 { bytes(t) as u32 / 2 }
    fn SysStringByteLen(t: usize) -> u32 { bytes(t) as u32 }
    fn SysReAllocString(p: *mut usize, t: *const u16) -> i32 { let n = SysAllocString(t); SysFreeString(*p); *p = n; (n != 0) as i32 }
    fn SysReAllocStringLen(p: *mut usize, t: *const u16, n: u32) -> i32 { let n = SysAllocStringLen(t, n); SysFreeString(*p); *p = n; (n != 0) as i32 }
    fn VariantInit(v: *mut Variant) { (*v).kind = 0 }
    fn VariantClear(v: *mut Variant) -> Hr { empty(v) }
    fn VariantCopy(to: *mut Variant, from: *const Variant) -> Hr { if to as usize == from as usize { return OK } match copied(&*from) { Ok(n) => { let r = empty(to); if r < 0 { return r } *to = n; OK } Err(e) => e } }
    fn VariantCopyInd(to: *mut Variant, from: *const Variant) -> Hr {
        let f = &*from;
        if f.kind & vt::BYREF == 0 { return VariantCopy(to, from) }
        let k = f.kind & !vt::BYREF;
        let inner = if k == vt::VARIANT { *(f.value as *const Variant) } else { let n = match k { 16 | 17 => 1, 2 | 11 | 18 => 2, 3 | 4 | 10 | 19 | 22 | 23 => 4, _ => 8 }; let mut v = Variant { kind: k, rest: [0; 3], value: 0, more: 0 }; std::ptr::copy_nonoverlapping(f.value as *const u8, &mut v.value as *mut usize as *mut u8, n); v };
        VariantCopy(to, &inner)
    }
    fn VariantChangeType(to: *mut Variant, from: *const Variant, flags: u16, kind: u16) -> Hr { match turned(&*from, kind, flags) { Ok(n) => { let r = empty(to); if r < 0 { return r } *to = n; OK } Err(e) => e } }
    fn VariantChangeTypeEx(to: *mut Variant, from: *const Variant, lang: u32, flags: u16, kind: u16) -> Hr { VariantChangeType(to, from, flags, kind) }
    fn SafeArrayCreate(kind: u16, n: u32, b: *const Bound) -> *mut Array { let mut b: Vec<_> = std::slice::from_raw_parts(b, n as usize).to_vec(); b.reverse(); array(kind, &b) }
    fn SafeArrayCreateVector(kind: u16, low: i32, n: u32) -> *mut Array { array(kind, &[Bound(n, low)]) }
    fn SafeArrayDestroy(a: *mut Array) -> Hr {
        if a.is_null() { return OK }
        if (*a).locks > 0 { return bad(0x8002_000d) }
        let k = array_kind(a);
        if held(k) { for i in 0..many(a) { one_gone(k, (*a).data + i * (*a).each as usize); } }
        k32::HeapFree(k32::HEAP, 0, (*a).data);
        k32::HeapFree(k32::HEAP, 0, a as usize - 16);
        OK
    }
    fn SafeArrayCopy(a: *const Array, out: *mut *mut Array) -> Hr { match array_copy(a) { Ok(n) => { *out = n; OK } Err(e) => e } }
    fn SafeArrayGetDim(a: *const Array) -> u32 { if a.is_null() { 0 } else { (*a).dims as u32 } }
    fn SafeArrayGetElemsize(a: *const Array) -> u32 { if a.is_null() { 0 } else { (*a).each } }
    fn SafeArrayGetVartype(a: *const Array, k: *mut u16) -> Hr { if a.is_null() { return ARGUMENT } *k = array_kind(a); OK }
    fn SafeArrayGetLBound(a: *const Array, d: u32, out: *mut i32) -> Hr { if a.is_null() { return ARGUMENT } let b = bounds(a); if d == 0 || d as usize > b.len() { return bad(0x8002_000b) } *out = b[b.len() - d as usize].1; OK }
    fn SafeArrayGetUBound(a: *const Array, d: u32, out: *mut i32) -> Hr { if a.is_null() { return ARGUMENT } let b = bounds(a); if d == 0 || d as usize > b.len() { return bad(0x8002_000b) } let x = b[b.len() - d as usize]; *out = x.1 + x.0 as i32 - 1; OK }
    fn SafeArrayLock(a: *mut Array) -> Hr { if a.is_null() { return ARGUMENT } (*a).locks += 1; OK }
    fn SafeArrayUnlock(a: *mut Array) -> Hr { if a.is_null() || (*a).locks == 0 { return ARGUMENT } (*a).locks -= 1; OK }
    fn SafeArrayAccessData(a: *mut Array, out: *mut usize) -> Hr { let r = SafeArrayLock(a); if r == OK { *out = (*a).data; } r }
    fn SafeArrayUnaccessData(a: *mut Array) -> Hr { SafeArrayUnlock(a) }
    fn SafeArrayGetElement(a: *const Array, at: *const i32, out: usize) -> Hr { if a.is_null() { return ARGUMENT } let Some(p) = place(a, at) else { return bad(0x8002_000b) }; let k = array_kind(a); if held(k) { one_copy(k, p, out) } else { std::ptr::copy_nonoverlapping(p as *const u8, out as *mut u8, (*a).each as usize); OK } }
    fn SafeArrayPutElement(a: *mut Array, at: *const i32, v: usize) -> Hr {
        if a.is_null() { return ARGUMENT }
        let Some(p) = place(a, at) else { return bad(0x8002_000b) };
        let k = array_kind(a);
        // (texts and objects are handed over as they are, not as the address of where they are)
        if held(k) { one_gone(k, p); if k == vt::VARIANT { one_copy(k, v, p) } else { one_copy(k, &v as *const usize as usize, p) } } else { std::ptr::copy_nonoverlapping(v as *const u8, p as *mut u8, (*a).each as usize); OK }
    }
    fn SetErrorInfo(x: u32, e: usize) -> Hr { if e != 0 { ask!(e, 1, () -> u32,); } let was = LAST.replace(e); if was != 0 { ask!(was, 2, () -> u32,); } OK }
    fn GetErrorInfo(x: u32, out: *mut usize) -> Hr { *out = LAST.replace(0); if *out == 0 { NO } else { OK } }
}

#[cfg(test)]
mod tests {
    use super::*;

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
