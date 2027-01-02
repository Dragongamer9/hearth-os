//! oleaut32's texts, values and lists: what programs hand each other when they use COM's ways of writing things down. Each is laid out differently in a
//! 32 bit program: that's only known in the functions that read and write them (`get`, `set`, `List`).

use crate::{com::{keep_bytes, keep_text, long, set_word, word, Hr, ARGUMENT, MEMORY, OK}, facts, k32, old, win::*};

// A BSTR: its length in bytes is in the 4 before it, and it ends with a 0 that isn't counted.
unsafe fn text(from: *const u8, n: usize) -> usize {
    let p = k32::HeapAlloc(k32::HEAP, 0, n + 16 + 2);
    if p == 0 { return 0 }
    *((p + 12) as *mut u32) = n as u32;
    if from.is_null() { std::ptr::write_bytes((p + 16) as *mut u8, 0, n); } else { std::ptr::copy_nonoverlapping(from, (p + 16) as *mut u8, n); }
    ((p + 16 + n) as *mut u16).write_unaligned(0);
    p + 16
}
unsafe fn bytes(t: usize) -> usize { if t == 0 { 0 } else { *((t - 4) as *const u32) as usize } }
unsafe fn another(t: usize) -> usize { if t == 0 { 0 } else { text(t as _, bytes(t)) } }

/// A VARIANT or PROPVARIANT: its kind, and 8 bytes further what it is: a number, or an address, or (in `more`) how much there is and then where.
#[derive(Clone, Copy, Default)]
pub struct Variant { pub kind: u16, pub rest: [u16; 3], pub value: usize, pub more: usize }
/// How long one is in the program.
fn size() -> usize { if old::on() { 16 } else { 24 } }
/// The kinds that fill all 8 bytes: broken numbers, money, dates, long ones.
fn wide8(kind: u16) -> bool { matches!(kind, 5..=7 | 14 | 20 | 21 | 64) }
pub unsafe fn get(p: *const u8) -> Variant {
    let (kind, rest) = (*(p as *const u16), (p.add(2) as *const [u16; 3]).read_unaligned());
    if !old::on() { return Variant { kind, rest, value: *(p.add(8) as *const usize), more: *(p.add(16) as *const usize) } }
    Variant { kind, rest, value: if wide8(kind) { (p.add(8) as *const usize).read_unaligned() } else { *(p.add(8) as *const u32) as usize }, more: *(p.add(12) as *const u32) as usize }
}
pub unsafe fn set(p: *mut u8, v: &Variant) {
    *(p as *mut u16) = v.kind;
    (p.add(2) as *mut [u16; 3]).write_unaligned(v.rest);
    if !old::on() { *(p.add(8) as *mut usize) = v.value; *(p.add(16) as *mut usize) = v.more; return }
    if wide8(v.kind) { (p.add(8) as *mut usize).write_unaligned(v.value); } else { *(p.add(8) as *mut u32) = v.value as u32; *(p.add(12) as *mut u32) = v.more as u32; }
}

const I2: u16 = facts::VT_I2 as u16; const I4: u16 = facts::VT_I4 as u16; const R4: u16 = facts::VT_R4 as u16; const R8: u16 = facts::VT_R8 as u16; const BSTR: u16 = facts::VT_BSTR as u16; const DISPATCH: u16 = facts::VT_DISPATCH as u16;
const ERROR: u16 = facts::VT_ERROR as u16; const BOOL: u16 = facts::VT_BOOL as u16; const VARIANT: u16 = facts::VT_VARIANT as u16; const UNKNOWN: u16 = facts::VT_UNKNOWN as u16; const ARRAY: u16 = facts::VT_ARRAY as u16; const BYREF: u16 = facts::VT_BYREF as u16;
const WRONG_KIND: Hr = facts::DISP_E_BADVARTYPE;
const CANT_BE: Hr = facts::DISP_E_TYPEMISMATCH;
const BAD_PLACE: Hr = facts::DISP_E_BADINDEX;
const PROP: Hr = facts::STG_E_INVALIDPARAMETER;

/// The kinds that are a number: nothing of theirs has to be given back.
fn plain(kind: u16) -> bool { matches!(kind, 0..=7 | 10 | 11 | 14 | 16..=23 | 64) }
unsafe fn let_go(o: usize) { if o != 0 { ask!(o, 2, () -> u32,); } }
unsafe fn empty(p: *mut u8) -> Hr {
    let v = get(p);
    let k = v.kind;
    if k & BYREF != 0 || plain(k) {}
    else if k & ARRAY != 0 { let r = SafeArrayDestroy(v.value as _); if r != 0 { return r } }
    else if k == BSTR { SysFreeString(v.value); }
    else if k == UNKNOWN || k == DISPATCH { let_go(v.value); }
    else { return WRONG_KIND }
    *(p as *mut u16) = 0;
    OK
}
unsafe fn copied(v: &Variant) -> Result<Variant, Hr> {
    let (k, mut n) = (v.kind, *v);
    if k & BYREF != 0 || plain(k) {}
    else if k & ARRAY != 0 { n.value = copy_list(v.value)?; }
    else if k == BSTR { n.value = another(v.value); }
    else if k == UNKNOWN || k == DISPATCH { if v.value != 0 { ask!(v.value, 1, () -> u32,); } }
    else { return Err(WRONG_KIND) }
    Ok(n)
}
/// What was there goes, the new one comes.
unsafe fn replace(to: *mut u8, v: Result<Variant, Hr>) -> Hr { match v { Ok(n) => { let r = empty(to); if r < 0 { return r } set(to, &n); OK } Err(e) => e } }

enum Is { Whole(i128), Broken(f64), Text(String), Truth(bool) }
unsafe fn read(v: &Variant) -> Option<Is> {
    let n = v.value;
    Some(match v.kind {
        0 => Is::Whole(0), I2 => Is::Whole(n as i16 as i128), I4 | ERROR | 22 => Is::Whole(n as i32 as i128), R4 => Is::Broken(f32::from_bits(n as u32) as f64), R8 => Is::Broken(f64::from_bits(n as u64)),
        BSTR => Is::Text(if n == 0 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(n as *const u16, bytes(n) / 2)) }),
        BOOL => Is::Truth(n as i16 != 0), 16 => Is::Whole(n as i8 as i128), 17 => Is::Whole(n as u8 as i128), 18 => Is::Whole(n as u16 as i128), 19 | 23 => Is::Whole(n as u32 as i128), 20 => Is::Whole(n as i64 as i128), 21 => Is::Whole(n as u64 as i128),
        _ => return None,
    })
}
/// Half goes to the even one, as COM rounds.
fn whole(f: f64) -> i128 { f.round_ties_even() as i128 }
unsafe fn turned(v: &Variant, kind: u16, flags: u16) -> Result<Variant, Hr> {
    if v.kind == kind { return copied(v) }
    let mut out = Variant { kind, ..Default::default() };
    let Some(is) = read(v) else { return Err(CANT_BE) };
    let number = |is: &Is| match is { Is::Whole(n) => Some(*n as f64), Is::Broken(f) => Some(*f), Is::Truth(b) => Some(if *b { -1.0 } else { 0.0 }), Is::Text(t) => t.trim().parse().ok() };
    let exact = |is: &Is| match is { Is::Whole(n) => Some(*n), Is::Text(t) => t.trim().parse().ok().or_else(|| t.trim().parse().ok().map(whole)), i => number(i).map(whole) };
    let fits = |lo: i128, hi: i128| -> Result<usize, Hr> { let n = exact(&is).ok_or(CANT_BE)?; if n < lo || n > hi { Err(facts::DISP_E_OVERFLOW) } else { Ok(n as usize) } };
    out.value = match kind {
        I2 => fits(i16::MIN as _, i16::MAX as _)?, I4 | 22 => fits(i32::MIN as _, i32::MAX as _)?, 16 => fits(-128, 127)?, 17 => fits(0, 255)?, 18 => fits(0, 65535)?, 19 | 23 => fits(0, u32::MAX as _)?, 20 => fits(i64::MIN as _, i64::MAX as _)?, 21 => fits(0, u64::MAX as _)?,
        R4 => (number(&is).ok_or(CANT_BE)? as f32).to_bits() as usize,
        R8 => number(&is).ok_or(CANT_BE)?.to_bits() as usize,
        BOOL => { let b = match &is { Is::Text(t) if t.trim().eq_ignore_ascii_case("true") => true, Is::Text(t) if t.trim().eq_ignore_ascii_case("false") => false, i => number(i).ok_or(CANT_BE)? != 0.0 }; if b { 0xffff } else { 0 } }
        BSTR => { let t = match &is { _ if v.kind == 0 => String::new(), Is::Whole(n) => n.to_string(), Is::Broken(f) => f.to_string(), Is::Truth(b) => if flags & 2 != 0 { if *b { "True" } else { "False" }.into() } else if *b { "-1".into() } else { "0".into() }, Is::Text(t) => t.clone() }; let t = w(&t); text(t.as_ptr() as _, t.len() * 2) }
        _ => return Err(CANT_BE),
    };
    Ok(out)
}

/// How many things a list has in one direction, and the number of the first.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Bound(u32, i32);
/// A SAFEARRAY: how many directions (2 bytes), flags (2), how long each thing is (4), how often it's locked (4), where they are, and its bounds, the last
/// direction first. In the 16 bytes before it we keep what kind is in it, as Windows does.
#[derive(Clone, Copy)]
struct List(usize);
impl List {
    unsafe fn dims(self) -> usize { *(self.0 as *const u16) as usize }
    unsafe fn each(self) -> usize { *((self.0 + 4) as *const u32) as usize }
    unsafe fn locks(self) -> *mut u32 { (self.0 + 8) as *mut u32 }
    fn at(self) -> usize { self.0 + if old::on() { 12 } else { 16 } }
    unsafe fn data(self) -> usize { word(self.at()) }
    unsafe fn bounds<'a>(self) -> &'a [Bound] { std::slice::from_raw_parts((self.at() + long()) as *const Bound, self.dims()) }
    unsafe fn many(self) -> usize { self.bounds().iter().map(|b| b.0 as usize).product() }
    unsafe fn kind(self) -> u16 { *((self.0 - 4) as *const u32) as u16 }
    /// Where one thing is: the program says the first direction first.
    unsafe fn place(self, at: *const i32) -> Option<usize> {
        let (b, mut i, mut by) = (self.bounds(), 0usize, 1usize);
        for d in 0..b.len() {
            let Bound(n, low) = b[b.len() - 1 - d];
            let x = (*at.add(d) as i64 - low as i64) as usize;
            if x >= n as usize { return None }
            i += x * by;
            by *= n as usize;
        }
        Some(self.data() + i * self.each())
    }
    unsafe fn bound(self, d: u32) -> Option<Bound> { let b = self.bounds(); b.get(b.len().checked_sub(d as usize).filter(|_| d != 0)?).copied() }
}
unsafe fn list(kind: u16, b: &[Bound]) -> usize {
    let each = match kind { 16 | 17 => 1, 2 | 11 | 18 => 2, 3 | 4 | 10 | 19 | 22 | 23 => 4, 5 | 6 | 7 | 20 | 21 => 8, 8 | 9 | 13 => long(), 14 => 16, 12 => size(), _ => return 0 };
    if b.is_empty() || b.len() > 60 { return 0 }
    let Some(all) = b.iter().try_fold(each, |n, b| n.checked_mul(b.0 as usize)) else { return 0 };
    let data = k32::HeapAlloc(k32::HEAP, 8, all.max(1));
    if data == 0 { return 0 }
    let p = k32::HeapAlloc(k32::HEAP, 8, 16 + 24 + b.len() * 8);
    if p == 0 { k32::HeapFree(k32::HEAP, 0, data); return 0 }
    let a = List(p + 16);
    *((a.0 - 4) as *mut u32) = kind as u32;
    *(a.0 as *mut u16) = b.len() as u16;
    *((a.0 + 2) as *mut u16) = 0x80 | match kind { BSTR => 0x100, UNKNOWN => 0x200, DISPATCH => 0x400, VARIANT => 0x800, _ => 0 };
    *((a.0 + 4) as *mut u32) = each as u32;
    set_word(a.at(), data);
    std::ptr::copy_nonoverlapping(b.as_ptr(), (a.at() + long()) as *mut Bound, b.len());
    a.0
}
/// One thing of a list, as the value it is.
unsafe fn one_copy(kind: u16, from: usize, to: usize) -> Hr {
    match kind {
        VARIANT => match copied(&get(from as _)) { Ok(v) => set(to as _, &v), Err(e) => return e },
        BSTR => set_word(to, another(word(from))),
        _ => { let o = word(from); if o != 0 { ask!(o, 1, () -> u32,); } set_word(to, o); }
    }
    OK
}
unsafe fn one_gone(kind: u16, at: usize) { match kind { VARIANT => { empty(at as _); } BSTR => SysFreeString(word(at)), _ => let_go(word(at)) } }
fn held(kind: u16) -> bool { matches!(kind, BSTR | UNKNOWN | DISPATCH | VARIANT) }
unsafe fn copy_list(a: usize) -> Result<usize, Hr> {
    if a == 0 { return Ok(0) }
    let (a, n) = (List(a), List(list(List(a).kind(), List(a).bounds())));
    if n.0 == 0 { return Err(MEMORY) }
    let (kind, each) = (a.kind(), a.each());
    if held(kind) { for i in 0..a.many() { one_copy(kind, a.data() + i * each, n.data() + i * each); } } else { std::ptr::copy_nonoverlapping(a.data() as *const u8, n.data() as *mut u8, a.many() * each); }
    Ok(n.0)
}

win! {
    fn SysAllocString(t: *const u16) -> usize { if t.is_null() { 0 } else { text(t as _, k32::lstrlenW(t) as usize * 2) } }
    fn SysAllocStringLen(t: *const u16, n: u32) -> usize { text(t as _, n as usize * 2) }
    fn SysAllocStringByteLen(t: *const u8, n: u32) -> usize { text(t, n as usize) }
    fn SysFreeString(t: usize) { if t != 0 { k32::HeapFree(k32::HEAP, 0, t - 16); } }
    fn SysStringLen(t: usize) -> u32 { bytes(t) as u32 / 2 }
    fn SysStringByteLen(t: usize) -> u32 { bytes(t) as u32 }
    fn SysReAllocString(p: *mut usize, t: *const u16) -> i32 { let n = SysAllocString(t); SysFreeString(*p); *p = n; (n != 0) as i32 }
    fn SysReAllocStringLen(p: *mut usize, t: *const u16, n: u32) -> i32 { let n = SysAllocStringLen(t, n); SysFreeString(*p); *p = n; (n != 0) as i32 }
    fn VariantInit(p: *mut u16) { *p = 0 }
    fn VariantClear(p: *mut u8) -> Hr { empty(p) }
    fn VariantCopy(to: *mut u8, from: *const u8) -> Hr { if to as usize == from as usize { return OK } replace(to, copied(&get(from))) }
    fn VariantCopyInd(to: *mut u8, from: *const u8) -> Hr {
        let f = get(from);
        if f.kind & BYREF == 0 { return VariantCopy(to, from) }
        let kind = f.kind & !BYREF;
        let inner = if kind == VARIANT { get(f.value as _) } else {
            let n = match kind { 16 | 17 => 1, 2 | 11 | 18 => 2, 3 | 4 | 10 | 19 | 22 | 23 => 4, k if wide8(k) => 8, _ => long() };
            let mut v = Variant { kind, ..Default::default() };
            std::ptr::copy_nonoverlapping(f.value as *const u8, &mut v.value as *mut usize as *mut u8, n);
            v
        };
        replace(to, copied(&inner))
    }
    fn VariantChangeType(to: *mut u8, from: *const u8, flags: u16, kind: u16) -> Hr { replace(to, turned(&get(from), kind, flags)) }
    fn VariantChangeTypeEx(to: *mut u8, from: *const u8, lang: u32, flags: u16, kind: u16) -> Hr { VariantChangeType(to, from, flags, kind) }

    fn PropVariantClear(p: *mut u8) -> Hr {
        if p.is_null() { return OK }
        let v = get(p);
        let free = |a: usize| { if a != 0 { k32::HeapFree(k32::HEAP, 0, a); } };
        let all = |f: &dyn Fn(usize)| { for i in 0..v.value as u32 as usize { f(word(v.more + i * long())); } free(v.more); };
        match v.kind {
            30 | 31 | 72 => free(v.value),
            65 | 70 => free(v.more),
            66..=69 => let_go(v.value),
            k if k & 0x1000 != 0 => match k & 0xfff { 30 | 31 => all(&free), 8 => all(&|t| SysFreeString(t)), k if plain(k) || k == 72 => free(v.more), _ => return PROP },
            _ => if empty(p) < 0 { return PROP },
        }
        std::ptr::write_bytes(p, 0, size());
        OK
    }
    fn PropVariantCopy(to: *mut u8, from: *const u8) -> Hr {
        let mut n = get(from);
        match n.kind {
            31 => n.value = keep_text(&wide(n.value as _)),
            30 => { let mut b = narrow(n.value as _).into_bytes(); b.push(0); n.value = keep_bytes(&b); }
            72 => n.value = keep_bytes(std::slice::from_raw_parts(n.value as *const u8, 16)),
            65 => n.more = keep_bytes(std::slice::from_raw_parts(n.more as *const u8, n.value as u32 as usize)),
            _ => match copied(&n) { Ok(v) => n = v, Err(_) => return PROP },
        }
        set(to, &n);
        OK
    }

    fn SafeArrayCreate(kind: u16, n: u32, b: *const Bound) -> usize { let mut b: Vec<_> = std::slice::from_raw_parts(b, n as usize).to_vec(); b.reverse(); list(kind, &b) }
    fn SafeArrayCreateVector(kind: u16, low: i32, n: u32) -> usize { list(kind, &[Bound(n, low)]) }
    fn SafeArrayDestroy(a: usize) -> Hr {
        if a == 0 { return OK }
        let a = List(a);
        if *a.locks() > 0 { return facts::DISP_E_ARRAYISLOCKED }
        let k = a.kind();
        if held(k) { for i in 0..a.many() { one_gone(k, a.data() + i * a.each()); } }
        k32::HeapFree(k32::HEAP, 0, a.data());
        k32::HeapFree(k32::HEAP, 0, a.0 - 16);
        OK
    }
    fn SafeArrayCopy(a: usize, out: *mut usize) -> Hr { match copy_list(a) { Ok(n) => { *out = n; OK } Err(e) => e } }
    fn SafeArrayGetDim(a: usize) -> u32 { if a == 0 { 0 } else { List(a).dims() as u32 } }
    fn SafeArrayGetElemsize(a: usize) -> u32 { if a == 0 { 0 } else { List(a).each() as u32 } }
    fn SafeArrayGetVartype(a: usize, k: *mut u16) -> Hr { if a == 0 { return ARGUMENT } *k = List(a).kind(); OK }
    fn SafeArrayGetLBound(a: usize, d: u32, out: *mut i32) -> Hr { if a == 0 { return ARGUMENT } match List(a).bound(d) { Some(b) => { *out = b.1; OK } None => BAD_PLACE } }
    fn SafeArrayGetUBound(a: usize, d: u32, out: *mut i32) -> Hr { if a == 0 { return ARGUMENT } match List(a).bound(d) { Some(b) => { *out = b.1 + b.0 as i32 - 1; OK } None => BAD_PLACE } }
    fn SafeArrayLock(a: usize) -> Hr { if a == 0 { return ARGUMENT } *List(a).locks() += 1; OK }
    fn SafeArrayUnlock(a: usize) -> Hr { if a == 0 || *List(a).locks() == 0 { return ARGUMENT } *List(a).locks() -= 1; OK }
    fn SafeArrayAccessData(a: usize, out: *mut usize) -> Hr { let r = SafeArrayLock(a); if r == OK { *out = List(a).data(); } r }
    fn SafeArrayUnaccessData(a: usize) -> Hr { SafeArrayUnlock(a) }
    fn SafeArrayGetElement(a: usize, at: *const i32, out: usize) -> Hr { if a == 0 { return ARGUMENT } let a = List(a); let Some(p) = a.place(at) else { return BAD_PLACE }; if held(a.kind()) { one_copy(a.kind(), p, out) } else { std::ptr::copy_nonoverlapping(p as *const u8, out as *mut u8, a.each()); OK } }
    fn SafeArrayPutElement(a: usize, at: *const i32, v: usize) -> Hr {
        if a == 0 { return ARGUMENT }
        let a = List(a);
        let Some(p) = a.place(at) else { return BAD_PLACE };
        let k = a.kind();
        // (texts and objects are handed over as they are, not as the address of where they are)
        if held(k) { one_gone(k, p); if k == VARIANT { one_copy(k, v, p) } else { let v = v as u64; one_copy(k, &v as *const u64 as usize, p) } } else { std::ptr::copy_nonoverlapping(v as *const u8, p as *mut u8, a.each()); OK }
    }
}
