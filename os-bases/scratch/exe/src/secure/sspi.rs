//! secur32.dll, for TLS ("Schannel"): a program sends and reads by itself, and we turn what it has into what goes over the network and back.
//! Only as the one who calls: serving others, and signing in with a Windows account (NTLM, Kerberos), isn't here, and is said so in Windows' own numbers.
use std::{io::{Read, Write}, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc, Mutex}};

use super::{certs, room::{self, slice, text_a, text_w, Is, Piece}, talk, trust::Revoked, Rules, Watch};
use crate::{facts::*, old, path, win::*};

const NAMES: [&str; 3] = ["Microsoft Unified Security Protocol Provider", "Schannel", "Default TLS SSP"];
// What a piece of data can grow by: TLS 1.2 puts 8 bytes more before it, and an answer to new keys can come along at the end.
const BEFORE: usize = 13;
const BEHIND: usize = 80;
const MOST: usize = 16384;

#[derive(Clone)]
struct Asked { rules: Rules, old: bool, new: bool }
struct Talk { t: rustls::ClientConnection, watch: Arc<Watch>, closing: bool, failed: bool }
type List<T> = Mutex<Vec<(usize, Arc<T>)>>;
static ASKED: List<Asked> = Mutex::new(Vec::new());
static TALKS: List<Mutex<Talk>> = Mutex::new(Vec::new());
fn keep<T>(l: &List<T>, t: T) -> usize { static NEXT: AtomicU32 = AtomicU32::new(0x0059_0010); let h = NEXT.fetch_add(16, SeqCst) as usize; l.lock().unwrap().push((h, Arc::new(t))); h }
unsafe fn of<T>(l: &List<T>, h: usize) -> Option<Arc<T>> { if h == 0 { return None } let n = room::get(h); l.lock().unwrap().iter().find(|x| x.0 == n).map(|x| x.1.clone()) }
unsafe fn gone<T>(l: &List<T>, h: usize) -> i32 { if h == 0 { return SEC_E_INVALID_HANDLE } let n = room::get(h); let t = { let mut l = l.lock().unwrap(); l.iter().position(|x| x.0 == n).map(|i| l.swap_remove(i)) }; if t.is_some() { SEC_E_OK } else { SEC_E_INVALID_HANDLE } }

/// The pieces of memory a program hands over, each with what it's for.
unsafe fn pieces(d: usize) -> Vec<Is> { if d == 0 { return Vec::new() } let d = Is(d, "SecBufferDesc"); (0..d.four("cBuffers") as usize).map(|i| Is(d.word("pBuffers") + i * room::long("SecBuffer"), "SecBuffer")).collect() }
unsafe fn kind(b: &Is) -> u32 { b.four("BufferType") & !SECBUFFER_ATTRMASK }
unsafe fn with<'a>(v: &'a [Is], k: u32) -> Option<&'a Is> { v.iter().find(|b| kind(b) == k) }
unsafe fn now_is(b: &Is, k: u32, n: usize, at: usize) { b.set_four("BufferType", k); b.set_four("cbBuffer", n as u32); if at != 0 { b.set_word("pvBuffer", at); } }
/// How long the first record is, its head included, when all of it is there.
fn record(b: &[u8]) -> Option<usize> { let n = 5 + u16::from_be_bytes([*b.get(3)?, *b.get(4)?]) as usize; (b.len() >= n).then_some(n) }

impl Talk {
    fn out(&mut self) -> Vec<u8> { let mut v = Vec::new(); while self.t.wants_write() { if self.t.write_tls(&mut v).is_err() { break } } v }
    /// One record in. What's in it is asked for afterwards.
    fn take(&mut self, mut r: &[u8]) -> Result<rustls::IoState, i32> {
        let mut s = None;
        while !r.is_empty() {
            match self.t.read_tls(&mut r) { Ok(0) | Err(_) => return Err(SEC_E_INVALID_TOKEN), Ok(_) => {} }
            s = Some(self.t.process_new_packets().map_err(|e| { self.failed = true; self.why(&e) })?);
        }
        s.ok_or(SEC_E_INVALID_TOKEN)
    }
    fn why(&self, e: &rustls::Error) -> i32 {
        if let rustls::Error::InvalidCertificate(_) = e {
            let s = self.watch.shown.lock().unwrap().clone().unwrap_or_default();
            return match certs::worst(s.wrong, s.other_name) { CERT_E_CN_NO_MATCH => SEC_E_WRONG_PRINCIPAL, CERT_E_EXPIRED => SEC_E_CERT_EXPIRED, CERT_E_UNTRUSTEDROOT | CERT_E_CHAINING => SEC_E_UNTRUSTED_ROOT, CERT_E_WRONG_USAGE => SEC_E_CERT_WRONG_USAGE, e @ (CRYPT_E_REVOKED | CRYPT_E_REVOCATION_OFFLINE) => e, _ => SEC_E_CERT_UNKNOWN }
        }
        match e { rustls::Error::DecryptError => SEC_E_DECRYPT_FAILURE, rustls::Error::PeerIncompatible(_) => SEC_E_ALGORITHM_MISMATCH, rustls::Error::NoApplicationProtocol => SEC_E_APPLICATION_PROTOCOL_MISMATCH, rustls::Error::AlertReceived(_) => SEC_E_ILLEGAL_MESSAGE, _ => SEC_E_INVALID_TOKEN }
    }
}

unsafe fn ask(name: &str, how: u32, data: usize, to: usize, until: *mut i64) -> i32 {
    if !NAMES.iter().any(|n| n.eq_ignore_ascii_case(name)) { return SEC_E_SECPKG_NOT_FOUND }
    if how & SECPKG_CRED_OUTBOUND == 0 { return SEC_E_UNSUPPORTED_FUNCTION }
    let mut a = Asked { rules: Rules::default(), old: true, new: true };
    if data != 0 {
        let (c, newer) = match *(data as *const u32) { SCH_CREDENTIALS_VERSION => (Is(data, "SCH_CREDENTIALS"), true), SCHANNEL_CRED_VERSION => (Is(data, "SCHANNEL_CRED"), false), _ => return SEC_E_UNKNOWN_CREDENTIALS };
        // (showing who you are with a certificate of your own: not here yet)
        if c.four("cCreds") != 0 { return SEC_E_UNKNOWN_CREDENTIALS }
        let f = c.four("dwFlags");
        let has = |b: u32| f & b != 0;
        a.rules.by_itself = has(SCH_CRED_MANUAL_CRED_VALIDATION);
        a.rules.name = !has(SCH_CRED_NO_SERVERNAME_CHECK);
        a.rules.revoked = if has(SCH_CRED_REVOCATION_CHECK_CHAIN | SCH_CRED_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT) { Revoked::All } else if has(SCH_CRED_REVOCATION_CHECK_END_CERT) { Revoked::End } else { Revoked::DontAsk };
        if has(SCH_CRED_IGNORE_NO_REVOCATION_CHECK | SCH_CRED_IGNORE_REVOCATION_OFFLINE) { a.rules.overlook |= CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION; }
        let (v12, v13) = (SP_PROT_TLS1_2_CLIENT, SP_PROT_TLS1_3_CLIENT);
        if newer {
            let (n, p) = (c.four("cTlsParameters"), c.word("pTlsParameters"));
            if n > 0 && p != 0 { let off = Is(p, "TLS_PARAMETERS").four("grbitDisabledProtocols"); (a.old, a.new) = (off & v12 == 0, off & v13 == 0); }
        } else {
            let on = c.four("grbitEnabledProtocols");
            if on != 0 { (a.old, a.new) = (on & v12 != 0, on & v13 != 0); }
        }
        if !a.old && !a.new { return SEC_E_ALGORITHM_MISMATCH }
    }
    let h = keep(&ASKED, a);
    room::set(to, h);
    room::set(to + room::word(), 0x5C4A);
    if !until.is_null() { until.write_unaligned(i64::MAX); }
    SEC_E_OK
}

/// The names of what will be spoken, as they stand in the piece for it: a length before each.
unsafe fn spoken(b: &Is) -> Vec<Vec<u8>> {
    let all = slice(b.word("pvBuffer"), b.four("cbBuffer") as usize);
    let (Some(h), mut v) = (all.get(4..10), Vec::new()) else { return Vec::new() };
    if h[..4] != 2u32.to_le_bytes() { return v }
    let mut r = all.get(10..10 + u16::from_le_bytes([h[4], h[5]]) as usize).unwrap_or(&[]);
    while let Some((n, rest)) = r.split_first() { let Some(x) = rest.get(..*n as usize) else { break }; v.push(x.to_vec()); r = &rest[*n as usize..]; }
    v
}
#[allow(clippy::too_many_arguments)]
unsafe fn step(cred: usize, ctx: usize, host: &str, req: u32, input: usize, new: usize, output: usize, attrs: *mut u32, until: *mut i64) -> i32 {
    let (ins, outs) = (pieces(input), pieces(output));
    if !attrs.is_null() { *attrs = req & !(ISC_REQ_DELEGATE | ISC_REQ_MUTUAL_AUTH | ISC_REQ_USE_SUPPLIED_CREDS); }
    if !until.is_null() { until.write_unaligned(i64::MAX); }
    let first = ctx == 0 || room::get(ctx) == 0;
    let talk = if first {
        let Some(c) = of(&ASKED, cred) else { return SEC_E_INVALID_HANDLE };
        let mut rules = c.rules.clone();
        rules.by_itself |= req & ISC_REQ_MANUAL_CRED_VALIDATION != 0;
        let also = with(&ins, SECBUFFER_APPLICATION_PROTOCOLS).map_or(Vec::new(), |b| spoken(b));
        let Ok((t, watch)) = talk(host, rules, also, c.old, c.new) else { return SEC_E_INTERNAL_ERROR };
        if new == 0 { return SEC_E_INVALID_HANDLE }
        room::set(new, keep(&TALKS, Mutex::new(Talk { t, watch, closing: false, failed: false })));
        room::set(new + room::word(), 0x5C4B);
        of(&TALKS, new)
    } else { if new != 0 && new != ctx { room::set(new, room::get(ctx)); room::set(new + room::word(), 0x5C4B); } of(&TALKS, ctx) };
    let Some(talk) = talk else { return SEC_E_INVALID_HANDLE };
    let mut talk = talk.lock().unwrap();
    let mut r = SEC_I_CONTINUE_NEEDED;
    if talk.closing { r = SEC_E_OK; } else if !first {
        let Some(token) = with(&ins, SECBUFFER_TOKEN) else { return SEC_E_INVALID_TOKEN };
        let b = slice(token.word("pvBuffer"), token.four("cbBuffer") as usize).to_vec();
        let mut at = 0;
        // (once it's agreed, what's left belongs to what follows: it's given back untouched)
        while talk.t.is_handshaking() {
            let Some(n) = record(&b[at..]) else { break };
            if let Err(e) = talk.take(&b[at..at + n]) { r = e; break }
            at += n;
        }
        let other = ins.iter().find(|x| x.0 != token.0 && matches!(kind(x), SECBUFFER_EMPTY | SECBUFFER_EXTRA | SECBUFFER_MISSING));
        if r == SEC_I_CONTINUE_NEEDED {
            if !talk.t.is_handshaking() { r = SEC_E_OK; }
            if at == 0 && r != SEC_E_OK { if let Some(x) = other { let want = if b.len() < 5 { 5 } else { 5 + u16::from_be_bytes([b[3], b[4]]) as usize }; now_is(x, SECBUFFER_MISSING, want - b.len(), 0); } return SEC_E_INCOMPLETE_MESSAGE }
            if let Some(x) = other { if at < b.len() { now_is(x, SECBUFFER_EXTRA, b.len() - at, token.word("pvBuffer") + at); } else { now_is(x, SECBUFFER_EMPTY, 0, 0); } }
        }
    }
    let o = talk.out();
    if let Some(t) = with(&outs, SECBUFFER_TOKEN).or(outs.first()) {
        if o.is_empty() { t.set_four("cbBuffer", 0); } else if req & ISC_REQ_ALLOCATE_MEMORY != 0 {
            let p = old::malloc(o.len());
            std::ptr::copy_nonoverlapping(o.as_ptr(), p as *mut u8, o.len());
            now_is(t, SECBUFFER_TOKEN, o.len(), p);
            if !attrs.is_null() { *attrs |= ISC_RET_ALLOCATED_MEMORY; }
        } else {
            if (t.four("cbBuffer") as usize) < o.len() || t.word("pvBuffer") == 0 { return SEC_E_INSUFFICIENT_MEMORY }
            std::ptr::copy_nonoverlapping(o.as_ptr(), t.word("pvBuffer") as *mut u8, o.len());
            now_is(t, SECBUFFER_TOKEN, o.len(), 0);
        }
    } else if !o.is_empty() { return SEC_E_INVALID_TOKEN }
    for a in outs.iter().filter(|b| kind(b) == SECBUFFER_ALERT) { a.set_four("cbBuffer", 0); }
    r
}

/// What a package is: memory that FreeContextBuffer takes back.
unsafe fn package(wide_ones: bool) -> usize {
    let mut p = Piece::new(512);
    let i = p.make("SecPkgInfoW");
    i.set_four("fCapabilities", SECPKG_FLAG_INTEGRITY | SECPKG_FLAG_PRIVACY | SECPKG_FLAG_CONNECTION | SECPKG_FLAG_MULTI_REQUIRED | SECPKG_FLAG_EXTENDED_ERROR | SECPKG_FLAG_STREAM | SECPKG_FLAG_CLIENT_ONLY);
    i.set_two("wVersion", 1);
    i.set_two("wRPCID", UNISP_RPC_ID as u16);
    i.set_four("cbMaxToken", 24576);
    for (part, t) in [("Name", NAMES[0]), ("Comment", "Schannel Security Package")] { let b: Vec<u8> = if wide_ones { w(t).iter().flat_map(|c| c.to_le_bytes()).collect() } else { t.into() }; let at = p.bytes(&b); i.set_word(part, at); }
    i.0
}
unsafe fn tell(h: usize, what: u32, to: usize, wide_ones: bool) -> i32 {
    let Some(t) = of(&TALKS, h) else { return SEC_E_INVALID_HANDLE };
    let t = t.lock().unwrap();
    let suite = t.t.negotiated_cipher_suite();
    let newer = t.t.protocol_version() == Some(rustls::ProtocolVersion::TLSv1_3);
    let bits = || suite.map_or(0, |s| if format!("{:?}", s.suite()).contains("AES_128") { 128 } else { 256 });
    match what {
        SECPKG_ATTR_STREAM_SIZES => { let s = Is(to, "SecPkgContext_StreamSizes"); for (p, n) in [("cbHeader", BEFORE), ("cbTrailer", BEHIND), ("cbMaximumMessage", MOST), ("cBuffers", 4), ("cbBlockSize", 1)] { s.set_four(p, n as u32); } }
        SECPKG_ATTR_SIZES => { let s = Is(to, "SecPkgContext_Sizes"); for (p, n) in [("cbMaxToken", 24576), ("cbMaxSignature", 0), ("cbBlockSize", 1), ("cbSecurityTrailer", BEFORE + BEHIND)] { s.set_four(p, n as u32); } }
        SECPKG_ATTR_REMOTE_CERT_CONTEXT => { let s = t.watch.shown.lock().unwrap().clone().unwrap_or_default(); if s.certs.is_empty() { return SEC_E_NO_CREDENTIALS } room::set(to, certs::shown(&s.certs)); }
        SECPKG_ATTR_CONNECTION_INFO => {
            if suite.is_none() { return SEC_E_INVALID_HANDLE }
            let s = Is(to, "SecPkgContext_ConnectionInfo");
            let n = format!("{:?}", suite.unwrap().suite());
            let (hash, hashed) = if n.contains("SHA384") { (CALG_SHA_384, 384) } else { (CALG_SHA_256, 256) };
            for (p, v) in [("dwProtocol", if newer { SP_PROT_TLS1_3_CLIENT } else { SP_PROT_TLS1_2_CLIENT }), ("aiCipher", if n.contains("CHACHA") { 0 } else if bits() == 128 { CALG_AES_128 } else { CALG_AES_256 }), ("dwCipherStrength", bits()), ("aiHash", hash), ("dwHashStrength", hashed), ("aiExch", CALG_ECDH_EPHEM), ("dwExchStrength", 256)] { s.set_four(p, v); }
        }
        SECPKG_ATTR_CIPHER_INFO => {
            let Some(c) = suite else { return SEC_E_INVALID_HANDLE };
            let s = Is(to, "SecPkgContext_CipherInfo");
            std::ptr::write_bytes(to as *mut u8, 0, room::long(s.1));
            let id = u16::from(c.suite()) as u32;
            for (p, v) in [("dwVersion", 1), ("dwProtocol", if newer { 0x304 } else { 0x303 }), ("dwCipherSuite", id), ("dwBaseCipherSuite", id), ("dwCipherLen", bits()), ("dwCipherBlockLen", 16)] { s.set_four(p, v); }
            put(&w(&format!("{:?}", c.suite()).replace("TLS13_", "TLS_")), s.at("szCipherSuite") as *mut u16, 64);
            put(&w(if bits() == 128 || format!("{:?}", c.suite()).contains("AES") { "AES" } else { "CHACHA20_POLY1305" }), s.at("szCipher") as *mut u16, 64);
        }
        SECPKG_ATTR_APPLICATION_PROTOCOL => {
            let s = Is(to, "SecPkgContext_ApplicationProtocol");
            std::ptr::write_bytes(to as *mut u8, 0, room::long(s.1));
            if let Some(p) = t.t.alpn_protocol() { s.set_four("ProtoNegoStatus", SecApplicationProtocolNegotiationStatus_Success); s.set_four("ProtoNegoExt", SecApplicationProtocolNegotiationExt_ALPN); *(s.at("ProtocolIdSize") as *mut u8) = p.len() as u8; std::ptr::copy_nonoverlapping(p.as_ptr(), s.at("ProtocolId") as *mut u8, p.len()); }
        }
        SECPKG_ATTR_PACKAGE_INFO => room::set(to, package(wide_ones)),
        _ => return SEC_E_UNSUPPORTED_FUNCTION,
    }
    SEC_E_OK
}
/// All of these in one list, which many programs ask for instead of each by its name.
unsafe fn table(letter: char) -> usize {
    static MADE: [std::sync::atomic::AtomicUsize; 2] = [const { std::sync::atomic::AtomicUsize::new(0) }; 2];
    let at = &MADE[(letter == 'A') as usize];
    if at.load(SeqCst) == 0 {
        let mut p = Piece::new(room::long("SecurityFunctionTableW") + 16);
        let t = p.make("SecurityFunctionTableW");
        t.set_four("dwVersion", SECURITY_SUPPORT_PROVIDER_INTERFACE_VERSION);
        for n in ["EnumerateSecurityPackagesW", "AcquireCredentialsHandleW", "FreeCredentialsHandle", "InitializeSecurityContextW", "AcceptSecurityContext", "CompleteAuthToken", "DeleteSecurityContext", "ApplyControlToken", "QueryContextAttributesW", "FreeContextBuffer", "QuerySecurityPackageInfoW", "EncryptMessage", "DecryptMessage"] {
            let real = match n.strip_suffix('W') { Some(n) => format!("{n}{letter}"), None => n.into() };
            t.set_word(n, if old::on() { old::stub(&real) } else { find(&real) }.unwrap_or(0));
        }
        at.store(t.0, SeqCst);
    }
    at.load(SeqCst)
}
unsafe fn known(n: &str) -> bool { NAMES.iter().any(|x| x.eq_ignore_ascii_case(n)) }

win! {
    fn AcquireCredentialsHandleW(who: usize, name: *const u16, how: u32, id: usize, data: usize, key: usize, arg: usize, to: usize, until: *mut i64) -> i32 { ask(&wide(name), how, data, to, until) }
    fn AcquireCredentialsHandleA(who: usize, name: *const u8, how: u32, id: usize, data: usize, key: usize, arg: usize, to: usize, until: *mut i64) -> i32 { ask(&narrow(name), how, data, to, until) }
    fn FreeCredentialsHandle(h: usize) -> i32 { gone(&ASKED, h) }
    fn InitializeSecurityContextW(cred: usize, ctx: usize, host: usize, req: u32, a: u32, b: u32, input: usize, c: u32, new: usize, output: usize, attrs: *mut u32, until: *mut i64) -> i32 { step(cred, ctx, &text_w(host, u32::MAX), req, input, new, output, attrs, until) }
    fn InitializeSecurityContextA(cred: usize, ctx: usize, host: usize, req: u32, a: u32, b: u32, input: usize, c: u32, new: usize, output: usize, attrs: *mut u32, until: *mut i64) -> i32 { step(cred, ctx, &text_a(host, u32::MAX), req, input, new, output, attrs, until) }
    fn AcceptSecurityContext(cred: usize, ctx: usize, input: usize, req: u32, b: u32, new: usize, output: usize, attrs: *mut u32, until: *mut i64) -> i32 { SEC_E_UNSUPPORTED_FUNCTION }
    fn CompleteAuthToken(ctx: usize, t: usize) -> i32 { SEC_E_UNSUPPORTED_FUNCTION }
    fn DeleteSecurityContext(h: usize) -> i32 { gone(&TALKS, h) }
    fn FreeContextBuffer(p: usize) -> i32 { if p != 0 { room::free(p); } SEC_E_OK }
    fn ApplyControlToken(h: usize, input: usize) -> i32 {
        let Some(t) = of(&TALKS, h) else { return SEC_E_INVALID_HANDLE };
        let v = pieces(input);
        let Some(b) = with(&v, SECBUFFER_TOKEN).filter(|b| b.four("cbBuffer") >= 4) else { return SEC_E_INVALID_TOKEN };
        if *(b.word("pvBuffer") as *const u32) != SCHANNEL_SHUTDOWN { return SEC_E_UNSUPPORTED_FUNCTION }
        let mut t = t.lock().unwrap();
        t.t.send_close_notify();
        t.closing = true;
        SEC_E_OK
    }
    fn QueryContextAttributesW(h: usize, what: u32, to: usize) -> i32 { tell(h, what, to, true) }
    fn QueryContextAttributesA(h: usize, what: u32, to: usize) -> i32 { tell(h, what, to, false) }
    fn QueryContextAttributesExW(h: usize, what: u32, to: usize, n: u32) -> i32 { tell(h, what, to, true) }
    fn QueryContextAttributesExA(h: usize, what: u32, to: usize, n: u32) -> i32 { tell(h, what, to, false) }
    fn EncryptMessage(h: usize, how: u32, m: usize, n: u32) -> i32 {
        let Some(t) = of(&TALKS, h) else { return SEC_E_INVALID_HANDLE };
        let mut t = t.lock().unwrap();
        if t.t.is_handshaking() || t.failed { return SEC_E_CONTEXT_EXPIRED }
        let v = pieces(m);
        let (Some(head), Some(data), Some(tail)) = (with(&v, SECBUFFER_STREAM_HEADER), with(&v, SECBUFFER_DATA), with(&v, SECBUFFER_STREAM_TRAILER)) else { return SEC_E_INVALID_TOKEN };
        let b = slice(data.word("pvBuffer"), data.four("cbBuffer") as usize).to_vec();
        if b.len() > MOST { return SEC_E_INVALID_PARAMETER }
        if t.t.writer().write_all(&b).is_err() { return SEC_E_ENCRYPT_FAILURE }
        let o = t.out();
        let room: usize = [head, data, tail].iter().map(|x| x.four("cbBuffer") as usize).sum();
        if o.len() > room { t.failed = true; return SEC_E_BUFFER_TOO_SMALL }
        // (one piece after the other, full up to where it ends: sent one by one or together, it's the same)
        let mut left = &o[..];
        for x in [head, data, tail] { let n = left.len().min(x.four("cbBuffer") as usize); std::ptr::copy_nonoverlapping(left.as_ptr(), x.word("pvBuffer") as *mut u8, n); x.set_four("cbBuffer", n as u32); left = &left[n..]; }
        SEC_E_OK
    }
    fn DecryptMessage(h: usize, m: usize, n: u32, how: *mut u32) -> i32 {
        let Some(t) = of(&TALKS, h) else { return SEC_E_INVALID_HANDLE };
        let mut t = t.lock().unwrap();
        if t.failed { return SEC_E_CONTEXT_EXPIRED }
        let v = pieces(m);
        let Some(data) = with(&v, SECBUFFER_DATA).copied() else { return SEC_E_INVALID_TOKEN };
        let (at, b) = (data.word("pvBuffer"), slice(data.word("pvBuffer"), data.four("cbBuffer") as usize).to_vec());
        if !how.is_null() { *how = 0; }
        let (mut used, mut plain, mut over) = (0, Vec::new(), false);
        // (some records only say something to us, new keys for instance: then on to the next one)
        while plain.is_empty() && !over {
            let Some(n) = record(&b[used..]) else { break };
            let s = match t.take(&b[used..used + n]) { Ok(s) => s, Err(e) => return if e == SEC_E_INVALID_TOKEN { SEC_E_DECRYPT_FAILURE } else { e } };
            used += n;
            over = s.peer_has_closed();
            let had = plain.len();
            plain.resize(had + s.plaintext_bytes_to_read(), 0);
            if s.plaintext_bytes_to_read() > 0 && t.t.reader().read_exact(&mut plain[had..]).is_err() { return SEC_E_DECRYPT_FAILURE }
        }
        if used == 0 {
            let want = if b.len() < 5 { 5 } else { 5 + u16::from_be_bytes([b[3], b[4]]) as usize };
            now_is(&data, SECBUFFER_MISSING, want - b.len(), 0);
            return SEC_E_INCOMPLETE_MESSAGE
        }
        std::ptr::copy_nonoverlapping(plain.as_ptr(), (at + 5) as *mut u8, plain.len());
        let all = [(SECBUFFER_STREAM_HEADER, 5, at), (SECBUFFER_DATA, plain.len(), at + 5), (SECBUFFER_STREAM_TRAILER, used - 5 - plain.len(), at + 5 + plain.len())];
        let extra = (used < b.len()).then_some((SECBUFFER_EXTRA, b.len() - used, at + used));
        // (with fewer pieces than four, what's read and what's left are what counts)
        if v.len() >= 4 { for (x, (k, n, p)) in v.iter().zip(all.into_iter().chain([extra.unwrap_or((SECBUFFER_EMPTY, 0, 0))])) { now_is(x, k, n, p); } } else { for (x, (k, n, p)) in v.iter().zip([all[1]].into_iter().chain(extra)) { now_is(x, k, n, p); } }
        if over && plain.is_empty() { SEC_I_CONTEXT_EXPIRED } else { SEC_E_OK }
    }
    fn QuerySecurityPackageInfoW(n: *const u16, to: usize) -> i32 { if !known(&wide(n)) { return SEC_E_SECPKG_NOT_FOUND } room::set(to, package(true)); SEC_E_OK }
    fn QuerySecurityPackageInfoA(n: *const u8, to: usize) -> i32 { if !known(&narrow(n)) { return SEC_E_SECPKG_NOT_FOUND } room::set(to, package(false)); SEC_E_OK }
    fn EnumerateSecurityPackagesW(n: *mut u32, to: usize) -> i32 { *n = 1; room::set(to, package(true)); SEC_E_OK }
    fn EnumerateSecurityPackagesA(n: *mut u32, to: usize) -> i32 { *n = 1; room::set(to, package(false)); SEC_E_OK }
    fn InitSecurityInterfaceW() -> usize { table('W') }
    fn InitSecurityInterfaceA() -> usize { table('A') }
    fn GetUserNameExW(k: u32, to: *mut u16, n: *mut u32) -> u8 {
        // (the PC's name and yours: the other ways to say it are for a company's own network)
        if k != NameSamCompatible { set_error(ERROR_NONE_MAPPED); return 0 }
        let t = w(&format!("{}\\{}", crate::k32::env_get("COMPUTERNAME").unwrap_or_default(), path::places().user));
        let had = *n as usize;
        if had < t.len() + 1 || to.is_null() { *n = t.len() as u32 + 1; set_error(ERROR_MORE_DATA); return 0 }
        *n = put(&t, to, had);
        1
    }
}
