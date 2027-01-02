//! Whether who answers is who it says: every certificate is checked against the system's own list, with rustls-webpki. What's wrong is said in Windows'
//! own numbers, all of it at once, because a program may ask to overlook one thing and must not get another along with it.
use std::{collections::HashMap, sync::{Arc, Mutex, OnceLock}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use webpki::{CertRevocationList, EndEntityCert, Error, ExtendedKeyUsageValidator, ExpirationPolicy, KeyPurposeIdIter, KeyUsage, OwnedCertRevocationList, RevocationCheckDepth, RevocationOptionsBuilder, UnknownStatusPolicy};

use crate::facts::*;

pub type Roots = Arc<Vec<Vec<u8>>>;

/// The list that everything on the system goes by. SSL_CERT_FILE names another one, as it does for Linux' own programs.
pub fn system() -> Roots {
    static ALL: OnceLock<Roots> = OnceLock::new();
    ALL.get_or_init(|| {
        let named = std::env::var_os("SSL_CERT_FILE").filter(|f| !f.is_empty()).map(std::path::PathBuf::from);
        let usual = ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/cert.pem", "/etc/ca-certificates/extracted/tls-ca-bundle.pem"].map(std::path::PathBuf::from);
        // (one that's named and can't be read leaves nobody trusted: falling back to another list would be a surprise)
        let t = match named { Some(f) => std::fs::read(f).unwrap_or_default(), None => usual.iter().find_map(|f| std::fs::read(f).ok()).unwrap_or_default() };
        Arc::new(pem(&String::from_utf8_lossy(&t)))
    }).clone()
}
/// Every certificate in a text of "-----BEGIN CERTIFICATE-----".
pub fn pem(t: &str) -> Vec<Vec<u8>> { t.split("-----BEGIN CERTIFICATE-----").skip(1).filter_map(|p| from_base64(p.split("-----END").next()?)).collect() }
pub fn from_base64(t: &str) -> Option<Vec<u8>> {
    let (mut o, mut had, mut n) = (Vec::with_capacity(t.len() * 3 / 4), 0u32, 0);
    let mut c = t.bytes().filter(|b| !b.is_ascii_whitespace());
    for b in c.by_ref() {
        let v = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, b'/' => 63, b'=' => break, _ => return None };
        had = had << 6 | v as u32;
        n += 6;
        if n >= 8 { n -= 8; o.push((had >> n) as u8); had &= (1 << n) - 1; }
    }
    if c.any(|b| b != b'=') { None } else { Some(o) }
}
pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| { let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; [18, 12, 6, 0].into_iter().enumerate().map(move |(i, s)| if i > c.len() { '=' } else { A[(v >> s & 63) as usize] as char }) }).collect()
}

// ---- what's written in a certificate (X.690's way to write things down: a kind, a length, and what's in it)
/// (kind, what's in it, the whole of it, what comes after)
pub fn next(b: &[u8]) -> Option<(u8, &[u8], &[u8], &[u8])> {
    let (kind, l) = (*b.first()?, *b.get(1)? as usize);
    let (head, n) = if l < 128 { (2, l) } else { let k = l & 127; if k == 0 || k > 4 { return None } (2 + k, b.get(2..2 + k)?.iter().fold(0, |a, x| a << 8 | *x as usize)) };
    let end = head.checked_add(n)?;
    Some((kind, b.get(head..end)?, &b[..end], &b[end..]))
}
pub fn each(mut b: &[u8]) -> Vec<(u8, &[u8], &[u8])> { let mut v = Vec::new(); while let Some((k, i, w, r)) = next(b) { v.push((k, i, w)); b = r; } v }
pub fn oid(b: &[u8]) -> String {
    let (mut v, mut n) = (Vec::new(), 0u64);
    for x in b { n = n << 7 | (*x & 127) as u64; if *x < 128 { v.push(n); n = 0; } }
    let first = v.first().copied().unwrap_or(0);
    let a = (first / 40).min(2);
    std::iter::once(a).chain([first - a * 40]).chain(v.into_iter().skip(1)).map(|n| n.to_string()).collect::<Vec<_>>().join(".")
}
/// "260102120000Z" (or with four digits for the year), in seconds since 1970.
fn when(b: &[u8]) -> Option<i64> {
    let t = std::str::from_utf8(b).ok()?.strip_suffix('Z')?;
    let (y, r) = if t.len() == 12 { let y: i32 = t.get(..2)?.parse().ok()?; (if y < 50 { 2000 + y } else { 1900 + y }, &t[2..]) } else { (t.get(..4)?.parse().ok()?, t.get(4..)?) };
    let n = |i: usize| r.get(i..i + 2)?.parse::<i32>().ok();
    let mut m: libc::tm = unsafe { std::mem::zeroed() };
    (m.tm_year, m.tm_mon, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec) = (y - 1900, n(0)? - 1, n(2)?, n(4)?, n(6)?, n(8)?);
    Some(unsafe { libc::timegm(&mut m) })
}
pub struct Seen<'a> { pub version: u32, pub serial: &'a [u8], pub signed: &'a [u8], pub issuer: &'a [u8], pub from: i64, pub to: i64, pub subject: &'a [u8], pub key: &'a [u8], pub more: Vec<(&'a [u8], bool, &'a [u8])> }
pub fn read(der: &[u8]) -> Option<Seen<'_>> {
    let (0x30, all, ..) = next(der)? else { return None };
    let (0x30, tbs, ..) = next(all)? else { return None };
    let p = each(tbs);
    let v = p.first()?.0 == 0xa0;
    let version = if v { next(p[0].1)?.1.last().copied()? as u32 } else { 0 };
    let p = &p[v as usize..];
    if p.len() < 6 { return None }
    let t = each(p[3].1);
    let more = p[6..].iter().find(|x| x.0 == 0xa3).and_then(|x| next(x.1)).map_or(Vec::new(), |x| each(x.1).iter().filter_map(|e| { let e = each(e.1); Some((e.first()?.1, e.len() > 2 && e[1].1.first() != Some(&0), e.last()?.1)) }).collect());
    Some(Seen { version, serial: p[0].1, signed: p[1].2, issuer: p[2].2, from: when(t.first()?.1)?, to: when(t.get(1)?.1)?, subject: p[4].2, key: p[5].2, more })
}
impl<'a> Seen<'a> {
    pub fn extension(&self, id: &str) -> Option<&'a [u8]> { self.more.iter().find(|e| oid(e.0) == id).map(|e| e.2) }
    /// The other names it has: kind 2 is a site's, 1 a mail address.
    pub fn names(&self, kind: u8) -> Vec<String> { self.extension("2.5.29.17").and_then(next).map_or(Vec::new(), |x| each(x.1).iter().filter(|n| n.0 & 31 == kind).map(|n| String::from_utf8_lossy(n.1).into_owned()).collect()) }
    /// What it may be used for, when it says so.
    pub fn uses(&self) -> Option<Vec<String>> { self.extension("2.5.29.37").and_then(next).map(|x| each(x.1).iter().map(|u| oid(u.1)).collect()) }
    /// Where the list of the ones taken back is.
    fn lists(&self) -> Vec<String> {
        fn go(b: &[u8], to: &mut Vec<String>) { for (k, i, _) in each(b) { if k == 0x86 { to.push(String::from_utf8_lossy(i).into_owned()); } else if k & 0x20 != 0 { go(i, to); } } }
        let mut v = Vec::new();
        if let Some(e) = self.extension("2.5.29.31") { go(e, &mut v); }
        v.retain(|u| u.starts_with("http://"));
        v
    }
}
/// The parts of somebody's name: (which part, what it says).
pub fn name_parts(name: &[u8]) -> Vec<(String, String)> {
    let Some((_, sets, ..)) = next(name) else { return Vec::new() };
    each(sets).iter().flat_map(|s| each(s.1)).filter_map(|a| {
        let v = each(a.1);
        let (k, t, _) = *v.get(1)?;
        Some((oid(v[0].1), match k { 0x1e => String::from_utf16_lossy(&t.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()), 0x14 => t.iter().map(|b| *b as char).collect(), _ => String::from_utf8_lossy(t).into_owned() }))
    }).collect()
}

// ---- the check
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Revoked { DontAsk, End, All }
pub struct Ask<'a> { pub end: &'a [u8], pub between: &'a [Vec<u8>], pub roots: &'a [Vec<u8>], pub at: SystemTime, pub server: bool, pub revoked: Revoked }
/// From the one that was shown up to the one that's trusted, and what's wrong (0 is nothing).
#[derive(Clone, Debug, Default)]
pub struct Found { pub chain: Vec<Vec<u8>>, pub wrong: u32 }

struct AnyUse;
impl ExtendedKeyUsageValidator for AnyUse { fn validate(&self, _: KeyPurposeIdIter<'_, '_>) -> Result<(), Error> { Ok(()) } }
enum Use { Server(KeyUsage), Any(AnyUse) }
impl ExtendedKeyUsageValidator for Use { fn validate(&self, i: KeyPurposeIdIter<'_, '_>) -> Result<(), Error> { match self { Use::Server(k) => k.validate(i), Use::Any(a) => a.validate(i) } } }

pub fn provider() -> Arc<rustls::crypto::CryptoProvider> { static P: OnceLock<Arc<rustls::crypto::CryptoProvider>> = OnceLock::new(); P.get_or_init(|| Arc::new(rustls::crypto::ring::default_provider())).clone() }
fn unix(t: SystemTime) -> UnixTime { UnixTime::since_unix_epoch(t.duration_since(UNIX_EPOCH).unwrap_or_default()) }

fn way(a: &Ask, at: SystemTime, lists: Option<&[&CertRevocationList]>) -> Result<Vec<Vec<u8>>, Error> {
    let end = CertificateDer::from(a.end);
    let end = EndEntityCert::try_from(&end)?;
    let roots: Vec<CertificateDer> = a.roots.iter().map(|r| CertificateDer::from(&r[..])).collect();
    let (which, anchors): (Vec<usize>, Vec<_>) = roots.iter().enumerate().filter_map(|(i, r)| Some((i, webpki::anchor_from_trusted_cert(r).ok()?))).unzip();
    let between: Vec<CertificateDer> = a.between.iter().map(|c| CertificateDer::from(&c[..])).collect();
    let options = match lists { None => None, Some(l) => Some(RevocationOptionsBuilder::new(l).map_err(|_| Error::UnknownRevocationStatus)?.with_depth(if a.revoked == Revoked::End { RevocationCheckDepth::EndEntity } else { RevocationCheckDepth::Chain }).with_status_policy(UnknownStatusPolicy::Deny).with_expiration_policy(ExpirationPolicy::Enforce).build()) };
    let how = if a.server { Use::Server(KeyUsage::server_auth()) } else { Use::Any(AnyUse) };
    let p = provider();
    let found = end.verify_for_usage(p.signature_verification_algorithms.all, &anchors, &between, unix(at), how, options, None)?;
    let mut v = vec![a.end.to_vec()];
    v.extend(found.intermediate_certificates().map(|c| c.der().to_vec()));
    if let Some(i) = anchors.iter().position(|x| x.subject == found.anchor().subject && x.subject_public_key_info == found.anchor().subject_public_key_info) { v.push(a.roots[which[i]].clone()); }
    Ok(v)
}
fn number(e: &Error) -> u32 {
    match e {
        Error::CertExpired { .. } | Error::CertNotValidYet { .. } | Error::InvalidCertValidity => CERT_TRUST_IS_NOT_TIME_VALID,
        Error::CertRevoked => CERT_TRUST_IS_REVOKED,
        Error::UnknownRevocationStatus | Error::CrlExpired { .. } => CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION,
        Error::UnknownIssuer => CERT_TRUST_IS_PARTIAL_CHAIN,
        Error::InvalidSignatureForPublicKey | Error::SignatureAlgorithmMismatch => CERT_TRUST_IS_NOT_SIGNATURE_VALID,
        Error::UnsupportedSignatureAlgorithmContext(_) | Error::UnsupportedSignatureAlgorithmForPublicKeyContext(_) => CERT_TRUST_HAS_WEAK_SIGNATURE,
        Error::RequiredEkuNotFoundContext(_) => CERT_TRUST_IS_NOT_VALID_FOR_USAGE,
        Error::NameConstraintViolation => CERT_TRUST_HAS_EXCLUDED_NAME_CONSTRAINT,
        Error::PathLenConstraintViolated | Error::EndEntityUsedAsCa | Error::CaUsedAsEndEntity => CERT_TRUST_INVALID_BASIC_CONSTRAINTS,
        Error::UnsupportedCriticalExtension => CERT_TRUST_INVALID_EXTENSION,
        // (anything else that stands in the way is a no, too)
        _ => CERT_TRUST_IS_PARTIAL_CHAIN,
    }
}
/// Who made whom, as far as it can be followed by name only: what a program is shown of a chain that isn't good.
fn by_name(a: &Ask) -> Vec<Vec<u8>> {
    let mut v = vec![a.end.to_vec()];
    while v.len() < 10 {
        let now = v.last().unwrap();
        let Some(s) = read(now) else { break };
        if s.issuer == s.subject { break }
        let Some(up) = a.between.iter().chain(a.roots).find(|c| read(c).is_some_and(|c| c.subject == s.issuer)).filter(|c| !v.contains(c)) else { break };
        v.push(up.clone());
    }
    v
}
pub fn check(a: &Ask) -> Found {
    let Some(s) = read(a.end) else { return Found { chain: vec![a.end.to_vec()], wrong: CERT_TRUST_IS_PARTIAL_CHAIN } };
    let now = a.at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    // (the trusted one itself: somebody put it in the list to say just that)
    if a.roots.iter().any(|r| r == a.end) { return Found { chain: vec![a.end.to_vec()], wrong: if now < s.from || now > s.to { CERT_TRUST_IS_NOT_TIME_VALID } else { 0 } } }
    let first = way(a, a.at, None);
    let mut wrong = first.as_ref().err().map_or(0, number);
    let mut chain = first.ok();
    if wrong & CERT_TRUST_IS_NOT_TIME_VALID != 0 {
        // (and apart from its time? The latest moment at which it was good itself)
        let then = UNIX_EPOCH + Duration::from_secs(s.to.min(now).max(s.from).max(0) as u64);
        match way(a, then, None) { Ok(c) => chain = Some(c), Err(e) => wrong |= number(&e) }
    }
    if let (0, Some(c)) = (wrong, &chain) {
        if a.revoked != Revoked::DontAsk {
            // (the trusted one isn't in any list: it would have to be its own judge)
            let ask = if a.revoked == Revoked::End { &c[..1] } else { &c[..c.len().saturating_sub(1)] };
            let lists: Vec<Arc<CertRevocationList<'static>>> = ask.iter().filter_map(|c| read(c)).flat_map(|c| c.lists()).filter_map(|u| list(&u)).collect();
            let lists: Vec<&CertRevocationList> = lists.iter().map(|l| &**l).collect();
            if let Err(e) = way(a, a.at, Some(&lists)) { wrong |= match &e { Error::CertRevoked => CERT_TRUST_IS_REVOKED, _ => CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION }; }
        }
    }
    let chain = chain.unwrap_or_else(|| by_name(a));
    // (one that vouches for itself has no issuer to be missing)
    if wrong & CERT_TRUST_IS_PARTIAL_CHAIN != 0 || wrong & CERT_TRUST_INVALID_BASIC_CONSTRAINTS != 0 && chain.len() == 1 { if chain.last().and_then(|c| read(c)).is_some_and(|c| c.issuer == c.subject) { wrong = wrong & !(CERT_TRUST_IS_PARTIAL_CHAIN | CERT_TRUST_INVALID_BASIC_CONSTRAINTS) | CERT_TRUST_IS_UNTRUSTED_ROOT; } }
    Found { chain, wrong }
}
/// Whether it's for this site (or this address).
pub fn is_for(end: &[u8], host: &str) -> bool {
    let c = CertificateDer::from(end);
    let host = host.trim_end_matches('.').trim_matches(['[', ']']);
    match (EndEntityCert::try_from(&c), ServerName::try_from(host)) { (Ok(c), Ok(n)) => c.verify_is_valid_for_subject_name(&n).is_ok(), _ => false }
}

/// A list of the ones taken back, kept for an hour. Its signature is checked when it's used.
fn list(url: &str) -> Option<Arc<CertRevocationList<'static>>> {
    type Had = HashMap<String, (Instant, Option<Arc<CertRevocationList<'static>>>)>;
    static HAD: Mutex<Option<Had>> = Mutex::new(None);
    if let Some((t, l)) = HAD.lock().unwrap().get_or_insert_with(HashMap::new).get(url) { if t.elapsed() < Duration::from_secs(if l.is_some() { 3600 } else { 30 }) { return l.clone() } }
    let l = super::http::plain_get(url, 64 << 20).and_then(|b| OwnedCertRevocationList::from_der(&b).ok()).map(|l| Arc::new(CertRevocationList::Owned(l)));
    HAD.lock().unwrap().get_or_insert_with(HashMap::new).insert(url.into(), (Instant::now(), l.clone()));
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texts_there_and_back() {
        for b in [&b""[..], b"a", b"ab", b"abc", b"\xff\x00\x10\x83"] { assert_eq!(from_base64(&base64(b)).unwrap(), b); }
        assert_eq!(base64(b"ab"), "YWI=");
        assert!(from_base64("a*b").is_none() && from_base64("YW=I").is_none());
        assert_eq!(pem("x\n-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----\n"), [b"abc"]);
    }
    #[test]
    fn what_is_written_is_read() {
        assert_eq!(oid(&[0x2b, 6, 1, 5, 5, 7, 3, 1]), "1.3.6.1.5.5.7.3.1");
        assert_eq!(oid(&[0x55, 29, 17]), "2.5.29.17");
        assert_eq!((when(b"700101000010Z"), when(b"20270102000000Z"), when(b"27")), (Some(10), Some(1_798_848_000), None));
        assert_eq!(next(&[4, 2, 7, 8, 9]), Some((4, &[7, 8][..], &[4, 2, 7, 8][..], &[9][..])));
        assert!(next(&[4, 5, 1]).is_none() && next(&[4, 0x85, 1, 1, 1, 1, 1]).is_none() && read(b"no").is_none());
    }
    #[test]
    fn nonsense_is_nobody() { assert!(!is_for(b"x", "a.b") && check(&Ask { end: b"x", between: &[], roots: &[], at: SystemTime::now(), server: true, revoked: Revoked::DontAsk }).wrong != 0); }
}
