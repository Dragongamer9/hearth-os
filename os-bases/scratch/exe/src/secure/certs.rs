//! crypt32.dll: certificates, the places they're kept in, and whether a chain of them is good. The system's own list is the "Root" store; it can be read,
//! and no program can put anybody in it.
use std::{collections::HashMap, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc, Mutex}, time::SystemTime};

use super::{room::{self, slice, text_a, text_w, Is, Piece}, trust::{self, Ask, Revoked, Roots}};
use crate::{facts::*, k32, win::*};

fn no<T>(e: i32, v: T) -> T { set_error(e as u32); v }
const HEAD: usize = 32;
const MARK: u32 = 0x6365_7274;
// (before each one that's given out: a mark, how many hold it, and the store that's its own)
unsafe fn holders<'a>(c: usize) -> Option<&'a AtomicU32> { (c != 0 && *((c - HEAD) as *const u32) == MARK).then(|| &*((c - HEAD + 4) as *const AtomicU32)) }
pub unsafe fn der<'a>(c: usize) -> &'a [u8] { if c == 0 { return &[] } let c = Is(c, "CERT_CONTEXT"); slice(c.word("pbCertEncoded"), c.four("cbCertEncoded") as usize) }

/// A certificate as programs see it: one piece of memory with everything in it. `store`: the one that comes with it, and goes with it.
pub unsafe fn context(d: &[u8], store: usize) -> usize {
    let Some(s) = trust::read(d) else { return no(CRYPT_E_ASN1_BADTAG, 0) };
    let id = |b: &[u8]| { let mut t = trust::oid(b).into_bytes(); t.push(0); t };
    let (sign, key) = (trust::each(trust::next(s.signed).map_or(&[], |x| x.1)), trust::each(trust::next(s.key).map_or(&[], |x| x.1)));
    let (Some(sign0), Some(alg), Some(bits)) = (sign.first(), key.first().map(|k| trust::each(k.1)).filter(|a| !a.is_empty()), key.get(1).filter(|b| !b.1.is_empty())) else { return no(CRYPT_E_ASN1_BADTAG, 0) };
    let ids: usize = s.more.iter().map(|e| id(e.0).len() + 20).sum();
    let mut p = Piece::new(HEAD + room::long("CERT_CONTEXT") + room::long("CERT_INFO") + d.len() + s.serial.len() + (s.more.len() + 1) * room::long("CERT_EXTENSION") + ids + 512);
    let head = p.take(HEAD);
    (head as *mut [u32; 2]).write([MARK, 1]);
    ((head + 8) as *mut usize).write(store);
    let (c, i) = (p.make("CERT_CONTEXT"), p.make("CERT_INFO"));
    let whole = p.bytes(d);
    let in_it = |b: &[u8]| whole + (b.as_ptr() as usize - d.as_ptr() as usize);
    c.set_four("dwCertEncodingType", X509_ASN_ENCODING);
    c.set_word("pbCertEncoded", whole);
    c.set_four("cbCertEncoded", d.len() as u32);
    c.set_word("pCertInfo", i.0);
    c.set_word("hCertStore", store);
    i.set_four("dwVersion", s.version);
    // (numbers are written the other way round here, the smallest part first)
    let mut n: Vec<u8> = s.serial.iter().rev().copied().collect();
    while n.len() > 1 && n.last() == Some(&0) { n.pop(); }
    let at = p.bytes(&n);
    Is(i.at("SerialNumber"), "CRYPT_INTEGER_BLOB").set_blob(n.len(), at);
    for (part, b) in [("Issuer", s.issuer), ("Subject", s.subject)] { Is(i.at(part), "CRYPT_INTEGER_BLOB").set_blob(b.len(), in_it(b)); }
    for (part, t) in [("NotBefore", s.from), ("NotAfter", s.to)] { i.set_eight(part, filetime(t)); }
    let mut algorithm = |at: usize, name: &[u8], with: Option<&(u8, &[u8], &[u8])>| { let a = Is(at, "CRYPT_ALGORITHM_IDENTIFIER"); let t = p.bytes(&id(name)); a.set_word("pszObjId", t); if let Some(w) = with { Is(a.at("Parameters"), "CRYPT_INTEGER_BLOB").set_blob(w.2.len(), in_it(w.2)); } };
    algorithm(i.at("SignatureAlgorithm"), sign0.1, sign.get(1));
    let k = Is(i.at("SubjectPublicKeyInfo"), "CERT_PUBLIC_KEY_INFO");
    algorithm(k.at("Algorithm"), alg[0].1, alg.get(1));
    let b = Is(k.at("PublicKey"), "CRYPT_BIT_BLOB");
    b.set_blob(bits.1.len() - 1, in_it(bits.1) + 1);
    b.set_four("cUnusedBits", bits.1[0] as u32);
    if !s.more.is_empty() {
        let one = room::long("CERT_EXTENSION");
        let all = p.take(one * s.more.len());
        for (j, (n, must, v)) in s.more.iter().enumerate() { let e = Is(all + j * one, "CERT_EXTENSION"); let t = p.bytes(&id(n)); e.set_word("pszObjId", t); e.set_four("fCritical", *must as u32); Is(e.at("Value"), "CRYPT_INTEGER_BLOB").set_blob(v.len(), in_it(v)); }
        i.set_four("cExtension", s.more.len() as u32);
        i.set_word("rgExtension", all);
    }
    c.0
}
fn filetime(t: i64) -> u64 { ((t + 11_644_473_600) * 10_000_000) as u64 }
/// The first of these, with a store of its own that has all of them.
pub unsafe fn shown(certs: &[Vec<u8>]) -> usize {
    let Some(first) = certs.first() else { return 0 };
    let s = add(Store { certs: certs.iter().map(|c| context(c, 0)).filter(|c| *c != 0).collect(), ..Store::default() });
    let c = context(first, s);
    if c == 0 { CertCloseStore(s, 0); }
    c
}

// ---- stores
#[derive(Default)]
struct Store { certs: Vec<usize>, held: u32, fixed: bool, others: Vec<usize> }
static STORES: Mutex<Option<HashMap<usize, Store>>> = Mutex::new(None);
fn stores<T>(f: impl FnOnce(&mut HashMap<usize, Store>) -> T) -> T { f(STORES.lock().unwrap().get_or_insert_with(HashMap::new)) }
fn add(mut s: Store) -> usize { static NEXT: AtomicU32 = AtomicU32::new(0x0057_0010); let h = NEXT.fetch_add(16, SeqCst) as usize; s.held = 1; stores(|a| a.insert(h, s)); h }
/// Everything in it, also in the ones it's made of. The list of each keeps hold of them for as long as the store is there.
fn all_of(h: usize) -> Vec<usize> { fn go(a: &HashMap<usize, Store>, h: usize, deep: u32, v: &mut Vec<usize>) { if let Some(s) = a.get(&h).filter(|_| deep < 8) { v.extend(&s.certs); for o in &s.others { go(a, *o, deep + 1, v); } } } stores(|a| { let mut v = Vec::new(); go(a, h, 0, &mut v); v }) }
unsafe fn ders(h: usize) -> Vec<Vec<u8>> { all_of(h).iter().map(|c| der(*c).to_vec()).collect() }
unsafe fn by_name(n: &str, flags: u32) -> usize {
    let certs = match n.to_lowercase().as_str() {
        "root" | "authroot" => trust::system().iter().map(|c| context(c, 0)).filter(|c| *c != 0).collect(),
        // (your own ones, and those in between: there are none here, as on a new PC)
        "my" | "ca" | "trust" | "disallowed" | "trustedpeople" | "trustedpublisher" | "addressbook" | "smartcardroot" => Vec::new(),
        _ if flags & CERT_STORE_OPEN_EXISTING_FLAG != 0 => return no(err::NOT_FOUND as i32, 0),
        _ => return no(err::DENIED as i32, 0),
    };
    add(Store { certs, fixed: true, ..Store::default() })
}
unsafe fn put_in(h: usize, d: &[u8], how: u32, to: usize) -> i32 {
    if to != 0 { room::set(to, 0); }
    match stores(|a| a.get(&h).map(|s| s.fixed)) { None => return no(err::HANDLE as i32, 0), Some(true) => return no(err::DENIED as i32, 0), _ => {} }
    let had = all_of(h).into_iter().find(|c| der(*c) == d);
    let c = match had {
        Some(_) if how == CERT_STORE_ADD_NEW => return no(CRYPT_E_EXISTS, 0),
        Some(c) if how != CERT_STORE_ADD_ALWAYS => c,
        _ => { let c = context(d, 0); if c == 0 { return 0 } stores(|a| if let Some(s) = a.get_mut(&h) { s.certs.push(c); }); c }
    };
    if to != 0 { room::set(to, CertDuplicateCertificateContext(c)); }
    1
}
/// The next one after `was` that's wanted. (`was` is given back by this, as by Windows' own)
unsafe fn after(h: usize, was: usize, want: impl Fn(usize) -> bool) -> usize {
    let all = all_of(h);
    let from = if was == 0 { 0 } else { all.iter().position(|c| *c == was).map_or(all.len(), |i| i + 1) };
    CertFreeCertificateContext(was);
    match all[from.min(all.len())..].iter().find(|c| want(**c)) { Some(c) => CertDuplicateCertificateContext(*c), None => no(CRYPT_E_NOT_FOUND, 0) }
}
pub fn hash(kind: u32, b: &[u8]) -> Option<Vec<u8>> { let a = match kind { CALG_SHA1 => &ring::digest::SHA1_FOR_LEGACY_USE_ONLY, CALG_SHA_256 => &ring::digest::SHA256, CALG_SHA_384 => &ring::digest::SHA384, CALG_SHA_512 => &ring::digest::SHA512, _ => return None }; Some(ring::digest::digest(a, b).as_ref().to_vec()) }
/// Some bytes into the program's room; with none it's only told how many.
unsafe fn give(b: &[u8], to: usize, room: *mut u32) -> i32 { let had = *room as usize; *room = b.len() as u32; if to == 0 { return 1 } if had < b.len() { return no(facts_more(), 0) } std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, b.len()); 1 }
fn facts_more() -> i32 { ERROR_MORE_DATA as i32 }

// ---- names
const SHORT: &[(&str, &str)] = &[("2.5.4.3", "CN"), ("2.5.4.6", "C"), ("2.5.4.7", "L"), ("2.5.4.8", "S"), ("2.5.4.10", "O"), ("2.5.4.11", "OU"), ("2.5.4.5", "SERIALNUMBER"), ("1.2.840.113549.1.9.1", "E"), ("0.9.2342.19200300.100.1.25", "DC"), ("2.5.4.9", "STREET"), ("2.5.4.12", "T"), ("2.5.4.42", "G"), ("2.5.4.4", "SN")];
fn in_words(name: &[u8], how: u32) -> String {
    let mut p: Vec<String> = trust::name_parts(name).into_iter().map(|(k, v)| {
        let v = if v.is_empty() || v.contains([',', '+', '"', '\n', '<', '>', '#', ';', '=']) || v.starts_with(' ') || v.ends_with(' ') { format!("\"{}\"", v.replace('"', "\"\"")) } else { v };
        match how & 0xff { 1 => v, 2 => format!("{k}={v}"), _ => format!("{}={v}", SHORT.iter().find(|s| s.0 == k).map_or(format!("OID.{k}"), |s| s.1.into())) }
    }).collect();
    if how & CERT_NAME_STR_REVERSE_FLAG != 0 { p.reverse(); }
    p.join(if how & CERT_NAME_STR_SEMICOLON_FLAG != 0 { "; " } else if how & CERT_NAME_STR_CRLF_FLAG != 0 { "\r\n" } else { ", " })
}
/// All the names it's asked for: for a site there can be many.
unsafe fn names(c: usize, kind: u32, flags: u32, with: usize) -> Vec<String> {
    let Some(s) = trust::read(der(c)) else { return Vec::new() };
    let issuer = flags & CERT_NAME_ISSUER_FLAG != 0;
    let who = if issuer { s.issuer } else { s.subject };
    let parts = trust::name_parts(who);
    let one = |id: &str| parts.iter().rev().find(|p| p.0 == id).map(|p| p.1.clone());
    match kind {
        CERT_NAME_RDN_TYPE => vec![in_words(who, if with == 0 { 3 } else { *(with as *const u32) })],
        CERT_NAME_ATTR_TYPE => one(&text_a(with, u32::MAX)).into_iter().collect(),
        CERT_NAME_DNS_TYPE => { let v = if issuer { Vec::new() } else { s.names(2) }; if v.is_empty() { one("2.5.4.3").into_iter().collect() } else { v } }
        CERT_NAME_EMAIL_TYPE => { let v = if issuer { Vec::new() } else { s.names(1) }; if v.is_empty() { one("1.2.840.113549.1.9.1").into_iter().collect() } else { v } }
        CERT_NAME_SIMPLE_DISPLAY_TYPE | CERT_NAME_FRIENDLY_DISPLAY_TYPE => ["2.5.4.3", "2.5.4.11", "2.5.4.10", "1.2.840.113549.1.9.1"].iter().find_map(|i| one(i)).or_else(|| parts.first().map(|p| p.1.clone())).into_iter().collect(),
        _ => Vec::new(),
    }
}
/// With its end, as a number of letters: 1 is nothing. What doesn't fit is cut off.
unsafe fn said<T: Copy + Default>(v: Vec<Vec<T>>, all: bool, to: *mut T, room: u32) -> u32 {
    let mut t: Vec<T> = Vec::new();
    for (i, x) in v.into_iter().enumerate() { if i == 0 || all { t.extend(x); t.push(T::default()); } }
    if t.is_empty() || all { t.push(T::default()); }
    if to.is_null() || room == 0 { return t.len() as u32 }
    let n = t.len().min(room as usize);
    std::ptr::copy_nonoverlapping(t.as_ptr(), to, n);
    *to.add(n - 1) = T::default();
    n as u32
}

// ---- chains
struct Engine { roots: Option<Roots> }
static ENGINES: Mutex<Vec<(usize, Arc<Engine>)>> = Mutex::new(Vec::new());
// (what a chain needs to remember for its policy is in itself: the certificates and what's wrong)
unsafe fn show_chain(f: &trust::Found, between: &[Vec<u8>]) -> usize {
    let n = f.chain.len();
    let w = room::word();
    let mut p = Piece::new(HEAD + room::long("CERT_CHAIN_CONTEXT") + room::long("CERT_SIMPLE_CHAIN") + (n + 1) * (room::long("CERT_CHAIN_ELEMENT") + w + 32) + 256);
    let head = p.take(HEAD);
    (head as *mut [u32; 2]).write([MARK, 1]);
    let (c, s) = (p.make("CERT_CHAIN_CONTEXT"), p.make("CERT_SIMPLE_CHAIN"));
    let (one, list) = (p.take(w), p.take(w * n.max(1)));
    room::set(one, s.0);
    let status = |x: Is, wrong: u32, info: u32| { let t = Is(x.at("TrustStatus"), "CERT_TRUST_STATUS"); t.set_four("dwErrorStatus", wrong); t.set_four("dwInfoStatus", info); };
    for x in [c, s] { x.set_four("cbSize", room::long(x.1) as u32); status(x, f.wrong, 0); }
    c.set_four("cChain", 1);
    c.set_word("rgpChain", one);
    s.set_four("cElement", n as u32);
    s.set_word("rgpElement", list);
    for (i, d) in f.chain.iter().enumerate() {
        let e = p.make("CERT_CHAIN_ELEMENT");
        room::set(list + i * w, e.0);
        e.set_four("cbSize", room::long("CERT_CHAIN_ELEMENT") as u32);
        let own = trust::read(d).is_some_and(|c| c.issuer == c.subject);
        let last = i + 1 == n;
        // (a missing or strange issuer is the last one's; the rest is the first one's)
        let top = CERT_TRUST_IS_UNTRUSTED_ROOT | CERT_TRUST_IS_PARTIAL_CHAIN;
        status(e, if last { f.wrong & top } else { 0 } | if i == 0 { f.wrong & !top } else { 0 }, CERT_TRUST_HAS_NAME_MATCH_ISSUER | if own { CERT_TRUST_IS_SELF_SIGNED } else { 0 });
        e.set_word("pCertContext", if i == 0 { let all: Vec<Vec<u8>> = std::iter::once(d.clone()).chain(between.iter().cloned()).collect(); shown(&all) } else { context(d, 0) });
    }
    c.0
}
unsafe fn elements(chain: usize) -> Vec<Is> {
    let c = Is(chain, "CERT_CHAIN_CONTEXT");
    if chain == 0 || c.four("cChain") == 0 { return Vec::new() }
    let s = Is(room::get(c.word("rgpChain")), "CERT_SIMPLE_CHAIN");
    (0..s.four("cElement") as usize).map(|i| Is(room::get(s.word("rgpElement") + i * room::word()), "CERT_CHAIN_ELEMENT")).collect()
}
/// The one thing Windows says when there's something wrong: the worst.
pub fn worst(wrong: u32, other_name: bool) -> i32 {
    let is = |b: u32| wrong & b != 0;
    if is(CERT_TRUST_IS_NOT_SIGNATURE_VALID) { TRUST_E_CERT_SIGNATURE } else if is(CERT_TRUST_IS_UNTRUSTED_ROOT) { CERT_E_UNTRUSTEDROOT } else if is(CERT_TRUST_IS_PARTIAL_CHAIN) { CERT_E_CHAINING }
        else if is(CERT_TRUST_IS_REVOKED) { CRYPT_E_REVOKED } else if is(CERT_TRUST_IS_NOT_TIME_VALID) { CERT_E_EXPIRED } else if is(CERT_TRUST_IS_NOT_VALID_FOR_USAGE) { CERT_E_WRONG_USAGE } else if is(CERT_TRUST_HAS_WEAK_SIGNATURE) { TRUST_E_CERT_SIGNATURE }
        else if is(CERT_TRUST_HAS_EXCLUDED_NAME_CONSTRAINT) { CERT_E_INVALID_NAME } else if is(CERT_TRUST_INVALID_BASIC_CONSTRAINTS) { TRUST_E_BASIC_CONSTRAINTS } else if is(CERT_TRUST_INVALID_EXTENSION) { CERT_E_CRITICAL } else if other_name { CERT_E_CN_NO_MATCH }
        else if is(CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION) { CRYPT_E_REVOCATION_OFFLINE } else if wrong != 0 { CERT_E_CHAINING } else { 0 }
}
/// What of `wrong` a program's SECURITY_FLAG_IGNORE_… (or the policy's fdwChecks, which are the same) lets pass.
pub fn overlooked(f: u32) -> u32 {
    let has = |b: u32| f & b != 0;
    (if has(SECURITY_FLAG_IGNORE_UNKNOWN_CA) { CERT_TRUST_IS_UNTRUSTED_ROOT | CERT_TRUST_IS_PARTIAL_CHAIN } else { 0 }) | if has(SECURITY_FLAG_IGNORE_CERT_DATE_INVALID) { CERT_TRUST_IS_NOT_TIME_VALID } else { 0 } | if has(SECURITY_FLAG_IGNORE_WRONG_USAGE) { CERT_TRUST_IS_NOT_VALID_FOR_USAGE } else { 0 } | if has(SECURITY_FLAG_IGNORE_REVOCATION) { CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION } else { 0 }
}

// ---- bytes as text
fn to_text(b: &[u8], how: u32) -> Option<String> {
    let end = if how & CRYPT_STRING_NOCR != 0 { "\n" } else { "\r\n" };
    let lines = |t: String| if how & CRYPT_STRING_NOCRLF != 0 { t } else { t.as_bytes().chunks(64).map(|l| format!("{}{end}", String::from_utf8_lossy(l))).collect() };
    let around = |n: &str| format!("-----BEGIN {n}-----{end}{}-----END {n}-----{end}", lines(trust::base64(b)));
    Some(match how & 0xff { CRYPT_STRING_BASE64 => lines(trust::base64(b)), CRYPT_STRING_BASE64HEADER => around("CERTIFICATE"), CRYPT_STRING_BASE64REQUESTHEADER => around("NEW CERTIFICATE REQUEST"), CRYPT_STRING_BASE64X509CRLHEADER => around("X509 CRL"), CRYPT_STRING_HEXRAW => b.iter().map(|b| format!("{b:02x}")).collect::<String>() + if how & CRYPT_STRING_NOCRLF != 0 { "" } else { end }, _ => return None })
}
/// (the bytes, how they were written, where they began)
fn from_text(t: &str, how: u32) -> Option<(Vec<u8>, u32, u32)> {
    let head = || { let i = t.find("-----BEGIN ")?; let r = &t[i + 11..]; let b = &r[r.find("-----")? + 5..]; Some((trust::from_base64(&b[..b.find("-----END ")?])?, CRYPT_STRING_BASE64HEADER, i as u32)) };
    let plain = || trust::from_base64(t).map(|b| (b, CRYPT_STRING_BASE64, 0));
    let hex = || { let h: Vec<u32> = t.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_digit(16)).collect::<Option<_>>()?; (h.len() % 2 == 0).then(|| (h.chunks(2).map(|c| (c[0] << 4 | c[1]) as u8).collect(), how & 0xff, 0)) };
    let is = |b: &[u8]| !b.is_empty();
    match how & 0xff { CRYPT_STRING_BASE64HEADER | CRYPT_STRING_BASE64REQUESTHEADER | CRYPT_STRING_BASE64X509CRLHEADER => head(), CRYPT_STRING_BASE64 => plain(), CRYPT_STRING_BASE64_ANY => head().or_else(plain), CRYPT_STRING_ANY => head().or_else(|| plain().filter(|b| is(&b.0))), CRYPT_STRING_HEX | CRYPT_STRING_HEXRAW => hex(), _ => None }
}
unsafe fn text_out<T: Copy + Default>(t: Vec<T>, to: *mut T, n: *mut u32) -> i32 { let had = *n as usize; if to.is_null() { *n = t.len() as u32 + 1; return 1 } if had < t.len() + 1 { *n = t.len() as u32 + 1; return no(ERROR_MORE_DATA as i32, 0) } std::ptr::copy_nonoverlapping(t.as_ptr(), to, t.len()); *to.add(t.len()) = T::default(); *n = t.len() as u32; 1 }
unsafe fn bytes_out(t: String, how: u32, to: usize, n: *mut u32, skip: *mut u32, is: *mut u32) -> i32 { let Some((b, kind, at)) = from_text(&t, how) else { return no(ERROR_INVALID_DATA as i32, 0) }; if !skip.is_null() { *skip = at; } if !is.is_null() { *is = kind; } give(&b, to, n) }

win! {
    fn CertCreateCertificateContext(kind: u32, d: usize, n: u32) -> usize { if kind & 0xffff != X509_ASN_ENCODING { return no(err::PARAMETER as i32, 0) } let b = slice(d, n as usize); context(trust::next(b).map_or(b, |x| x.2), 0) }
    fn CertDuplicateCertificateContext(c: usize) -> usize { if let Some(n) = holders(c) { n.fetch_add(1, SeqCst); } c }
    fn CertFreeCertificateContext(c: usize) -> i32 { if let Some(n) = holders(c) { if n.fetch_sub(1, SeqCst) == 1 { let s = *((c - HEAD + 8) as *const usize); *((c - HEAD) as *mut u32) = 0; room::free(c - HEAD); if s != 0 { CertCloseStore(s, 0); } } } 1 }

    fn CertOpenStore(kind: usize, code: u32, p: usize, flags: u32, with: usize) -> usize {
        let named = if kind < 65536 { kind as u32 } else { match text_a(kind, u32::MAX).as_str() { "Memory" => CERT_STORE_PROV_MEMORY, "System" => CERT_STORE_PROV_SYSTEM_W, "Collection" => CERT_STORE_PROV_COLLECTION, _ => 0 } };
        match named {
            CERT_STORE_PROV_MEMORY | CERT_STORE_PROV_COLLECTION => add(Store::default()),
            CERT_STORE_PROV_SYSTEM_A | CERT_STORE_PROV_SYSTEM_REGISTRY_A => by_name(&text_a(with, u32::MAX), flags),
            CERT_STORE_PROV_SYSTEM_W | CERT_STORE_PROV_SYSTEM_REGISTRY_W => by_name(&text_w(with, u32::MAX), flags),
            _ => no(err::NOT_FOUND as i32, 0),
        }
    }
    fn CertOpenSystemStoreW(p: usize, n: *const u16) -> usize { by_name(&wide(n), 0) }
    fn CertOpenSystemStoreA(p: usize, n: *const u8) -> usize { by_name(&narrow(n), 0) }
    fn CertDuplicateStore(h: usize) -> usize { stores(|a| if let Some(s) = a.get_mut(&h) { s.held += 1; }); h }
    fn CertCloseStore(h: usize, flags: u32) -> i32 {
        if h == 0 { return 1 }
        let gone = stores(|a| { let Some(s) = a.get_mut(&h) else { return Err(()) }; s.held -= 1; Ok(if s.held == 0 || flags & CERT_CLOSE_STORE_FORCE_FLAG != 0 { a.remove(&h) } else { None }) });
        match gone { Err(()) => no(err::HANDLE as i32, 0), Ok(s) => { if let Some(s) = s { for c in s.certs { CertFreeCertificateContext(c); } for o in s.others { CertCloseStore(o, 0); } } 1 } }
    }
    fn CertAddStoreToCollection(h: usize, other: usize, flags: u32, order: u32) -> i32 { if h == other || !stores(|a| a.contains_key(&other) && a.contains_key(&h)) { return no(err::HANDLE as i32, 0) } CertDuplicateStore(other); stores(|a| if let Some(s) = a.get_mut(&h) { s.others.push(other); }); 1 }
    fn CertEnumCertificatesInStore(h: usize, was: usize) -> usize { after(h, was, |_| true) }
    fn CertAddCertificateContextToStore(h: usize, c: usize, how: u32, to: usize) -> i32 { put_in(h, der(c), how, to) }
    fn CertAddEncodedCertificateToStore(h: usize, kind: u32, d: usize, n: u32, how: u32, to: usize) -> i32 { put_in(h, slice(d, n as usize), how, to) }
    fn CertDeleteCertificateFromStore(c: usize) -> i32 { let in_it = stores(|a| { if a.values().any(|s| s.fixed && s.certs.contains(&c)) { return None } Some(a.values_mut().filter_map(|s| { let i = s.certs.iter().position(|x| *x == c)?; s.certs.remove(i); Some(()) }).count()) }); match in_it { None => no(err::DENIED as i32, 0), Some(n) => { for _ in 0..n + 1 { CertFreeCertificateContext(c); } 1 } } }
    fn CertFindCertificateInStore(h: usize, code: u32, flags: u32, kind: u32, with: usize, was: usize) -> usize {
        let blob = || { let b = Is(with, "CRYPT_INTEGER_BLOB"); slice(b.word("pbData"), b.four("cbData") as usize).to_vec() };
        let said = |t: String, issuer: bool| { let t = t.to_lowercase(); move |c: usize| trust::read(der(c)).is_some_and(|s| in_words(if issuer { s.issuer } else { s.subject }, 1).to_lowercase().contains(&t)) };
        match kind {
            CERT_FIND_ANY => after(h, was, |_| true),
            CERT_FIND_SHA1_HASH => { let b = blob(); after(h, was, |c| hash(CALG_SHA1, der(c)).as_ref() == Some(&b)) }
            CERT_FIND_SUBJECT_STR_W => after(h, was, said(text_w(with, u32::MAX), false)),
            CERT_FIND_SUBJECT_STR_A => after(h, was, said(text_a(with, u32::MAX), false)),
            CERT_FIND_ISSUER_STR_W => after(h, was, said(text_w(with, u32::MAX), true)),
            CERT_FIND_ISSUER_STR_A => after(h, was, said(text_a(with, u32::MAX), true)),
            CERT_FIND_SUBJECT_NAME => { let b = blob(); after(h, was, |c| trust::read(der(c)).is_some_and(|s| s.subject == b)) }
            CERT_FIND_EXISTING => after(h, was, |c| der(c) == der(with)),
            CERT_FIND_ISSUER_OF => { let Some(s) = trust::read(der(with)) else { return no(err::PARAMETER as i32, 0) }; after(h, was, |c| trust::read(der(c)).is_some_and(|c| c.subject == s.issuer)) }
            _ => { CertFreeCertificateContext(was); no(ERROR_NOT_SUPPORTED as i32, 0) }
        }
    }

    fn CertGetCertificateContextProperty(c: usize, kind: u32, to: usize, n: *mut u32) -> i32 { let a = match kind { CERT_SHA1_HASH_PROP_ID => CALG_SHA1, CERT_SHA256_HASH_PROP_ID => CALG_SHA_256, _ => return no(CRYPT_E_NOT_FOUND, 0) }; give(&hash(a, der(c)).unwrap_or_default(), to, n) }
    fn CryptHashCertificate(p: usize, kind: u32, flags: u32, d: usize, k: u32, to: usize, n: *mut u32) -> i32 { match hash(if kind == 0 { CALG_SHA1 } else { kind }, slice(d, k as usize)) { Some(h) => give(&h, to, n), None => no(NTE_BAD_ALGID, 0) } }
    fn CryptHashCertificate2(kind: *const u16, flags: u32, x: usize, d: usize, k: u32, to: usize, n: *mut u32) -> i32 { let a = match wide(kind).as_str() { "SHA1" => CALG_SHA1, "SHA256" => CALG_SHA_256, "SHA384" => CALG_SHA_384, "SHA512" => CALG_SHA_512, _ => return no(NTE_BAD_ALGID, 0) }; give(&hash(a, slice(d, k as usize)).unwrap_or_default(), to, n) }
    fn CertFindExtension(id: *const u8, n: u32, all: usize) -> usize { let id = narrow(id); (0..n as usize).map(|i| all + i * room::long("CERT_EXTENSION")).find(|e| text_a(Is(*e, "CERT_EXTENSION").word("pszObjId"), u32::MAX) == id).unwrap_or(0) }
    fn CertVerifyTimeValidity(at: *const u64, info: usize) -> i32 { let now = if at.is_null() { k32::filetime(SystemTime::now()) } else { at.read_unaligned() }; let i = Is(info, "CERT_INFO"); let t = |p: &str| (i.at(p) as *const u64).read_unaligned(); if now < t("NotBefore") { -1 } else { (now > t("NotAfter")) as i32 } }
    fn CertCompareCertificateName(kind: u32, a: usize, b: usize) -> i32 { let of = |p: usize| { let b = Is(p, "CRYPT_INTEGER_BLOB"); slice(b.word("pbData"), b.four("cbData") as usize) }; (of(a) == of(b)) as i32 }
    fn CertGetEnhancedKeyUsage(c: usize, flags: u32, to: usize, n: *mut u32) -> i32 {
        let uses = trust::read(der(c)).and_then(|s| s.uses());
        let (w, all) = (room::word(), uses.clone().unwrap_or_default());
        let head = room::long("CTL_USAGE").next_multiple_of(8);
        let need = head + all.len() * w + all.iter().map(|u| u.len() + 1).sum::<usize>();
        let had = *n as usize;
        *n = need as u32;
        if to != 0 {
            if had < need { return no(ERROR_MORE_DATA as i32, 0) }
            let u = Is(to, "CTL_USAGE");
            u.set_four("cUsageIdentifier", all.len() as u32);
            u.set_word("rgpszUsageIdentifier", if all.is_empty() { 0 } else { to + head });
            let mut at = to + head + all.len() * w;
            for (i, x) in all.iter().enumerate() { room::set(to + head + i * w, at); put(x.as_bytes(), at as *mut u8, x.len() + 1); at += x.len() + 1; }
        }
        // (none written down: good for everything, and that's said this way)
        set_error(if uses.is_none() { CRYPT_E_NOT_FOUND as u32 } else { 0 });
        1
    }
    fn CertGetNameStringW(c: usize, kind: u32, flags: u32, with: usize, to: *mut u16, n: u32) -> u32 { said(names(c, kind, flags, with).iter().map(|t| w(t)).collect(), flags & CERT_NAME_SEARCH_ALL_NAMES_FLAG != 0, to, n) }
    fn CertGetNameStringA(c: usize, kind: u32, flags: u32, with: usize, to: *mut u8, n: u32) -> u32 { said(names(c, kind, flags, with).into_iter().map(String::into_bytes).collect(), flags & CERT_NAME_SEARCH_ALL_NAMES_FLAG != 0, to, n) }
    fn CertNameToStrW(kind: u32, name: usize, how: u32, to: *mut u16, n: u32) -> u32 { let b = Is(name, "CRYPT_INTEGER_BLOB"); said(vec![w(&in_words(slice(b.word("pbData"), b.four("cbData") as usize), how))], false, to, n) }
    fn CertNameToStrA(kind: u32, name: usize, how: u32, to: *mut u8, n: u32) -> u32 { let b = Is(name, "CRYPT_INTEGER_BLOB"); said(vec![in_words(slice(b.word("pbData"), b.four("cbData") as usize), how).into_bytes()], false, to, n) }

    fn CertCreateCertificateChainEngine(how: usize, to: usize) -> i32 {
        let c = Is(how, "CERT_CHAIN_ENGINE_CONFIG");
        // (an older program's is shorter and ends before these)
        let only = if c.four("cbSize") as usize > c.at("hExclusiveRoot") - how { c.word("hExclusiveRoot") } else { 0 };
        static NEXT: AtomicU32 = AtomicU32::new(0x0058_0010);
        let h = NEXT.fetch_add(16, SeqCst) as usize;
        ENGINES.lock().unwrap().push((h, Arc::new(Engine { roots: if only != 0 { Some(Arc::new(ders(only))) } else { None } })));
        room::set(to, h);
        1
    }
    fn CertFreeCertificateChainEngine(h: usize) { ENGINES.lock().unwrap().retain(|e| e.0 != h); }
    fn CertGetCertificateChain(engine: usize, c: usize, at: *const u64, more: usize, how: usize, flags: u32, x: usize, to: usize) -> i32 {
        room::set(to, 0);
        let e = ENGINES.lock().unwrap().iter().find(|e| e.0 == engine).map(|e| e.1.clone());
        // (1 and 2 stand for the person's and the PC's own: both are the system's list)
        if engine > 2 && e.is_none() { return no(err::HANDLE as i32, 0) }
        let roots = e.and_then(|e| e.roots.clone()).unwrap_or_else(trust::system);
        let mut between = ders(Is(c, "CERT_CONTEXT").word("hCertStore"));
        if more != 0 { between.extend(ders(more)); }
        let mut server = false;
        if how != 0 { let u = Is(Is(Is(how, "CERT_CHAIN_PARA").at("RequestedUsage"), "CERT_USAGE_MATCH").at("Usage"), "CTL_USAGE"); server = (0..u.four("cUsageIdentifier") as usize).any(|i| text_a(room::get(u.word("rgpszUsageIdentifier") + i * room::word()), u32::MAX) == "1.3.6.1.5.5.7.3.1"); }
        let revoked = if flags & (CERT_CHAIN_REVOCATION_CHECK_CHAIN | CERT_CHAIN_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT) != 0 { Revoked::All } else if flags & CERT_CHAIN_REVOCATION_CHECK_END_CERT != 0 { Revoked::End } else { Revoked::DontAsk };
        let f = trust::check(&Ask { end: der(c), between: &between, roots: &roots, at: if at.is_null() { SystemTime::now() } else { k32::from_filetime(at.read_unaligned()) }, server, revoked });
        room::set(to, show_chain(&f, &between));
        1
    }
    fn CertDuplicateCertificateChain(c: usize) -> usize { if let Some(n) = holders(c) { n.fetch_add(1, SeqCst); } c }
    fn CertFreeCertificateChain(c: usize) { if let Some(n) = holders(c) { if n.fetch_sub(1, SeqCst) == 1 { for e in elements(c) { CertFreeCertificateContext(e.word("pCertContext")); } *((c - HEAD) as *mut u32) = 0; room::free(c - HEAD); } } }
    fn CertVerifyCertificateChainPolicy(kind: usize, chain: usize, how: usize, to: usize) -> i32 {
        // (only what we know how to judge: for the others it isn't said that all is well)
        if !matches!(kind as u32, CERT_CHAIN_POLICY_BASE | CERT_CHAIN_POLICY_SSL) || kind > 65535 || chain == 0 { return no(err::NOT_FOUND as i32, 0) }
        let mut wrong = Is(Is(chain, "CERT_CHAIN_CONTEXT").at("TrustStatus"), "CERT_TRUST_STATUS").four("dwErrorStatus");
        let (mut flags, mut other) = (0, false);
        if how != 0 {
            let p = Is(how, "CERT_CHAIN_POLICY_PARA");
            flags = p.four("dwFlags");
            let x = p.word("pvExtraPolicyPara");
            if kind as u32 == CERT_CHAIN_POLICY_SSL && x != 0 {
                let x = Is(x, "HTTPSPolicyCallbackData");
                let checks = x.four("fdwChecks");
                wrong &= !overlooked(checks);
                let name = text_w(x.word("pwszServerName"), u32::MAX);
                if x.four("dwAuthType") == AUTHTYPE_SERVER && !name.is_empty() && checks & SECURITY_FLAG_IGNORE_CERT_CN_INVALID == 0 { other = !elements(chain).first().is_some_and(|e| trust::is_for(der(e.word("pCertContext")), &name)); }
            }
        }
        if flags & CERT_CHAIN_POLICY_IGNORE_NOT_TIME_VALID_FLAG != 0 { wrong &= !CERT_TRUST_IS_NOT_TIME_VALID; }
        if flags & CERT_CHAIN_POLICY_ALLOW_UNKNOWN_CA_FLAG != 0 { wrong &= !(CERT_TRUST_IS_UNTRUSTED_ROOT | CERT_TRUST_IS_PARTIAL_CHAIN); }
        if flags & CERT_CHAIN_POLICY_IGNORE_WRONG_USAGE_FLAG != 0 { wrong &= !CERT_TRUST_IS_NOT_VALID_FOR_USAGE; }
        // (which one of them isn't known isn't told apart here: so only when it's said for the first one and for those above it)
        let both = CERT_CHAIN_POLICY_IGNORE_END_REV_UNKNOWN_FLAG | CERT_CHAIN_POLICY_IGNORE_CA_REV_UNKNOWN_FLAG;
        if flags & both == both { wrong &= !(CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION); }
        if flags & CERT_CHAIN_POLICY_IGNORE_INVALID_NAME_FLAG != 0 { other = false; }
        let e = worst(wrong, other);
        let s = Is(to, "CERT_CHAIN_POLICY_STATUS");
        s.set_four("dwError", e as u32);
        let none = e == 0 || other && e == CERT_E_CN_NO_MATCH;
        s.set_four("lChainIndex", if none { u32::MAX } else { 0 });
        s.set_four("lElementIndex", if none { u32::MAX } else if matches!(e, CERT_E_UNTRUSTEDROOT | CERT_E_CHAINING) { elements(chain).len().max(1) as u32 - 1 } else { 0 });
        1
    }

    fn CryptBinaryToStringW(b: usize, n: u32, how: u32, to: *mut u16, room: *mut u32) -> i32 { match to_text(slice(b, n as usize), how) { Some(t) => text_out(w(&t), to, room), None => no(err::PARAMETER as i32, 0) } }
    fn CryptBinaryToStringA(b: usize, n: u32, how: u32, to: *mut u8, room: *mut u32) -> i32 { match to_text(slice(b, n as usize), how) { Some(t) => text_out(t.into_bytes(), to, room), None => no(err::PARAMETER as i32, 0) } }
    fn CryptStringToBinaryW(t: usize, n: u32, how: u32, to: usize, room: *mut u32, skip: *mut u32, is: *mut u32) -> i32 { bytes_out(text_w(t, if n == 0 { u32::MAX } else { n }), how, to, room, skip, is) }
    fn CryptStringToBinaryA(t: usize, n: u32, how: u32, to: usize, room: *mut u32, skip: *mut u32, is: *mut u32) -> i32 { bytes_out(text_a(t, if n == 0 { u32::MAX } else { n }), how, to, room, skip, is) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytes_as_text() {
        let b: Vec<u8> = (0..60).collect();
        for how in [CRYPT_STRING_BASE64, CRYPT_STRING_BASE64HEADER, CRYPT_STRING_HEXRAW] { assert_eq!(from_text(&to_text(&b, how).unwrap(), how).unwrap().0, b); }
        assert_eq!(to_text(b"ab", CRYPT_STRING_BASE64 | CRYPT_STRING_NOCRLF).unwrap(), "YWI=");
        assert!(to_text(&b, CRYPT_STRING_BASE64).unwrap().starts_with("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4v\r\n"));
        assert!(from_text("zz", CRYPT_STRING_HEX).is_none() && from_text("YWI=", CRYPT_STRING_ANY).unwrap().1 == CRYPT_STRING_BASE64);
    }
    #[test]
    fn the_worst_comes_first() { assert!(worst(0, false) == 0 && worst(0, true) == CERT_E_CN_NO_MATCH && worst(CERT_TRUST_IS_NOT_TIME_VALID | CERT_TRUST_IS_UNTRUSTED_ROOT, true) == CERT_E_UNTRUSTEDROOT && worst(0x8000_0000, false) != 0); }
}
