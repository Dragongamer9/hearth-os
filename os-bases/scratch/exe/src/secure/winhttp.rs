//! winhttp.dll: how services, updaters and newer programs ask a server for something. A program can wait for each step, or go on and be called when it's done.
use std::sync::{atomic::Ordering::SeqCst, Arc};

use super::{certs, http::{self, fault, Fault, Through}, net::{self, no, Hand, Set, What}, room::{self, text_w, Is}};
use crate::{facts::*, old, win::*};

const SCHEMES: [u32; 3] = [WINHTTP_INTERNET_SCHEME_HTTP, WINHTTP_INTERNET_SCHEME_HTTPS, WINHTTP_INTERNET_SCHEME_FTP];
/// Everything that's wrong with who answered is one error here; which it was is told apart by a call before it.
unsafe fn known(x: &Hand, f: Fault) -> Fault {
    let Some(s) = &f.shown else { return f };
    let set = x.set.lock().unwrap().clone();
    let wrong = s.wrong & !certs::overlooked(set.overlook);
    let has = |b: u32| wrong & b != 0;
    let mut flags = 0;
    for (yes, b) in [(has(CERT_TRUST_IS_UNTRUSTED_ROOT | CERT_TRUST_IS_PARTIAL_CHAIN), WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CA), (has(CERT_TRUST_IS_NOT_TIME_VALID), WINHTTP_CALLBACK_STATUS_FLAG_CERT_DATE_INVALID), (has(CERT_TRUST_IS_REVOKED), WINHTTP_CALLBACK_STATUS_FLAG_CERT_REVOKED), (has(CERT_TRUST_REVOCATION_STATUS_UNKNOWN), WINHTTP_CALLBACK_STATUS_FLAG_CERT_REV_FAILED), (has(CERT_TRUST_IS_NOT_VALID_FOR_USAGE), WINHTTP_CALLBACK_STATUS_FLAG_CERT_WRONG_USAGE), (s.other_name && set.overlook & SECURITY_FLAG_IGNORE_CERT_CN_INVALID == 0, WINHTTP_CALLBACK_STATUS_FLAG_CERT_CN_INVALID)] { if yes { flags |= b; } }
    if flags == 0 { flags = WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CERT; }
    x.say(WINHTTP_CALLBACK_STATUS_SECURE_FAILURE, &raw const flags as usize, 4);
    fault(ERROR_WINHTTP_SECURE_FAILURE)
}
unsafe fn wrong(x: &Hand, which: u32, f: Fault) { let f = known(x, f); let r = Is(old::malloc(room::long("WINHTTP_ASYNC_RESULT")), "WINHTTP_ASYNC_RESULT"); r.set_word("dwResult", which as usize); r.set_four("dwError", f.code); x.say(WINHTTP_CALLBACK_STATUS_REQUEST_ERROR, r.0, room::long(r.1) as u32); room::free(r.0); }
fn of(h: usize, what: What) -> Option<Arc<Hand>> { let x = net::get(h); match x { Some(x) if x.what == what => Some(x), Some(_) => { set_error(ERROR_WINHTTP_INCORRECT_HANDLE_TYPE); None } None => { set_error(ERROR_INVALID_HANDLE); None } } }
fn sending(x: &Hand) { unsafe { x.say(WINHTTP_CALLBACK_STATUS_SENDING_REQUEST, 0, 0) } }
fn moved(x: &Hand, to: &str) { let v: Vec<u16> = w(to).into_iter().chain([0]).collect(); unsafe { x.say(WINHTTP_CALLBACK_STATUS_REDIRECT, v.as_ptr() as usize, v.len() as u32) } }
/// Waits for it, or has it done while the program goes on.
unsafe fn done(x: &Arc<Hand>, which: u32, f: impl FnOnce(&Arc<Hand>) -> Result<(), Fault> + Send + 'static) -> i32 {
    if x.set.lock().unwrap().later { x.later(move |x| if let Err(e) = f(x) { unsafe { wrong(x, which, e) } }); return 1 }
    match f(x) { Ok(()) => { set_error(0); 1 } Err(e) => no(known(x, e), 0) }
}
unsafe fn proxy_out(to: usize, kind: Option<(String, String)>) { let p = Is(to, "WINHTTP_PROXY_INFO"); p.set_four("dwAccessType", if kind.is_some() { WINHTTP_ACCESS_TYPE_NAMED_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY }); let (a, b) = kind.unwrap_or_default(); p.set_word("lpszProxy", net::handed(&a)); p.set_word("lpszProxyBypass", net::handed(&b)); }

win! {
    fn WinHttpCheckPlatform() -> i32 { 1 }
    fn WinHttpOpen(agent: *const u16, kind: u32, proxy: *const u16, not: *const u16, flags: u32) -> usize {
        let mut s = Set { agent: wide(agent), later: flags & WINHTTP_FLAG_ASYNC != 0, ..Set::default() };
        s.how.through = net::through(kind, wide(proxy), wide(not), WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY);
        net::new(What::Session, None, s).h
    }
    fn WinHttpConnect(h: usize, name: *const u16, port: u16, x: u32) -> usize {
        let Some(s) = of(h, What::Session) else { return 0 };
        let name = wide(name);
        if name.is_empty() || name.contains(['/', ' ', '@', '?', '#']) { set_error(ERROR_WINHTTP_INVALID_URL); return 0 }
        let set = s.set.lock().unwrap().clone();
        let c = net::new(What::Server, Some(s), set);
        *c.place.lock().unwrap() = (name, port);
        c.h
    }
    fn WinHttpOpenRequest(h: usize, verb: *const u16, object: *const u16, version: *const u16, from: *const u16, kinds: usize, flags: u32) -> usize {
        let Some(c) = of(h, What::Server) else { return 0 };
        let set = c.set.lock().unwrap().clone();
        let secret = flags & WINHTTP_FLAG_SECURE != 0;
        { let mut p = c.place.lock().unwrap(); if p.1 == 0 { p.1 = if secret { 443 } else { 80 }; } }
        let r = net::new(What::Request, Some(c), set);
        let (v, o, n) = (wide(verb), wide(object), wide(version));
        *r.ask.lock().unwrap() = (if v.is_empty() { "GET".into() } else { v }, if o.starts_with('/') || o == "*" { o } else { format!("/{o}") }, secret, if n.is_empty() { "HTTP/1.1".into() } else { n.to_uppercase() });
        let mut l = Vec::new();
        if !from.is_null() { l.push(("Referer".to_string(), wide(from))); }
        if kinds != 0 { let v: Vec<String> = (0..).map(|i| room::get(kinds + i * room::word())).take_while(|p| *p != 0).map(|p| text_w(p, u32::MAX)).collect(); if !v.is_empty() { l.push(("Accept".into(), v.join(", "))); } }
        *r.lines.lock().unwrap() = l;
        if flags & WINHTTP_FLAG_REFRESH != 0 { let _ = r.add("Pragma: no-cache", WINHTTP_ADDREQ_FLAG_ADD); }
        r.h
    }
    fn WinHttpAddRequestHeaders(h: usize, t: usize, n: u32, how: u32) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; x.add(&text_w(t, n), how).map_or_else(|f| no(f, 0), |_| 1) }
    fn WinHttpSendRequest(h: usize, t: usize, n: u32, body: usize, k: u32, total: u32, with: usize) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        if t != 0 { let t = text_w(t, n); if !t.is_empty() { if let Err(f) = x.add(&t, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE) { return no(f, 0) } } }
        if with != 0 { x.set.lock().unwrap().with = with; }
        // (a program that goes on keeps what it gave us as it is until we say we're done: but it's safer with us)
        let b = room::slice(body, k as usize).to_vec();
        done(&x, API_SEND_REQUEST, move |x| { x.send(&b, (total > 0).then_some(total as u64), &sending)?; unsafe { x.say(WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE, 0, 0) } Ok(()) })
    }
    fn WinHttpWriteData(h: usize, b: usize, n: u32, did: *mut u32) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        let v = room::slice(b, n as usize).to_vec();
        if !did.is_null() { *did = n; }
        done(&x, API_WRITE_DATA, move |x| { x.give(&v)?; unsafe { x.say(WINHTTP_CALLBACK_STATUS_WRITE_COMPLETE, &raw const n as usize, 4) } Ok(()) })
    }
    fn WinHttpReceiveResponse(h: usize, x: usize) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; done(&x, API_RECEIVE_RESPONSE, |x| { x.receive(&sending, &moved)?; unsafe { x.say(WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE, 0, 0) } Ok(()) }) }
    fn WinHttpQueryDataAvailable(h: usize, n: *mut u32) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        let (later, at) = (x.set.lock().unwrap().later, n as usize);
        done(&x, API_QUERY_DATA_AVAILABLE, move |x| { let k = x.here(|a, p| a.there(p))?.min(u32::MAX as usize) as u32; unsafe { if !later && at != 0 { *(at as *mut u32) = k; } x.say(WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE, &raw const k as usize, 4) } Ok(()) })
    }
    fn WinHttpReadData(h: usize, to: usize, n: u32, did: *mut u32) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        let (later, at) = (x.set.lock().unwrap().later, did as usize);
        done(&x, API_READ_DATA, move |x| {
            let b = unsafe { std::slice::from_raw_parts_mut(to as *mut u8, if to == 0 { 0 } else { n as usize }) };
            // (one that waits gets all it asked for, or up to the end; the other what's there)
            let mut all = 0;
            while all < b.len() { let k = x.here(|a, p| a.read(&mut b[all..], p))?; all += k; if k == 0 || later { break } }
            unsafe { if !later && at != 0 { *(at as *mut u32) = all as u32; } x.say(WINHTTP_CALLBACK_STATUS_READ_COMPLETE, to, all as u32) }
            Ok(())
        })
    }
    fn WinHttpQueryHeaders(h: usize, level: u32, name: *const u16, to: usize, n: *mut u32, index: *mut u32) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        let mut i = if index.is_null() { 0 } else { *index };
        match net::told(&x, level, &wide(name), &mut i) { Ok(t) => { let r = net::told_into(t, true, to, n); if r != 0 && !index.is_null() { *index = i; } r } Err(f) => no(f, 0) }
    }
    fn WinHttpCloseHandle(h: usize) -> i32 { if net::close(h, WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING) { 1 } else { set_error(ERROR_INVALID_HANDLE); 0 } }
    fn WinHttpSetStatusCallback(h: usize, call: Back, wants: u32, x: usize) -> usize { let Some(x) = net::get(h) else { set_error(ERROR_INVALID_HANDLE); return BAD }; let mut s = x.set.lock().unwrap(); s.wants = wants; std::mem::replace(&mut s.call, call) }
    fn WinHttpSetTimeouts(h: usize, name: i32, connect: i32, send: i32, receive: i32) -> i32 {
        let Some(x) = net::get(h) else { set_error(ERROR_INVALID_HANDLE); return 0 };
        // (0 and -1: no end to it)
        let t = |n: i32| net::ms(if n <= 0 { u32::MAX } else { n as u32 });
        let mut s = x.set.lock().unwrap();
        (s.how.connect, s.how.send, s.how.receive) = (t(connect), t(send), t(receive));
        1
    }
    fn WinHttpSetCredentials(h: usize, whose: u32, kind: u32, user: *const u16, pass: *const u16, x: usize) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        if kind != WINHTTP_AUTH_SCHEME_BASIC { set_error(ERROR_NOT_SUPPORTED); return 0 }
        let mut s = x.set.lock().unwrap();
        if whose == WINHTTP_AUTH_TARGET_PROXY { s.how.proxy_sign = format!("{}:{}", wide(user), wide(pass)); } else { (s.user, s.pass) = (wide(user), wide(pass)); }
        1
    }
    fn WinHttpQueryAuthSchemes(h: usize, all: *mut u32, first: *mut u32, whose: *mut u32) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        let r = x.here(|a, _| Ok((a.status, a.lines.iter().filter(|h| h.0.eq_ignore_ascii_case(if a.status == 407 { "proxy-authenticate" } else { "www-authenticate" })).filter_map(|h| Some(match h.1.split(' ').next()?.to_lowercase().as_str() { "basic" => WINHTTP_AUTH_SCHEME_BASIC, "ntlm" => WINHTTP_AUTH_SCHEME_NTLM, "digest" => WINHTTP_AUTH_SCHEME_DIGEST, "negotiate" => WINHTTP_AUTH_SCHEME_NEGOTIATE, _ => return None })).collect::<Vec<_>>())));
        match r { Ok((c, v)) if !v.is_empty() => { *all = v.iter().fold(0, |a, b| a | b); *first = v[0]; *whose = if c == 407 { WINHTTP_AUTH_TARGET_PROXY } else { WINHTTP_AUTH_TARGET_SERVER }; 1 } Ok(_) => { set_error(ERROR_INVALID_OPERATION); 0 } Err(f) => no(f, 0) }
    }

    fn WinHttpSetOption(h: usize, what: u32, at: usize, n: u32) -> i32 {
        if h == 0 { set_error(ERROR_INVALID_HANDLE); return 0 }
        let Some(x) = net::get(h) else { set_error(ERROR_INVALID_HANDLE); return 0 };
        let text = || text_w(at, if n == 0 { u32::MAX } else { n });
        let mut s = x.set.lock().unwrap();
        // (these are texts, or nothing at all)
        match what {
            WINHTTP_OPTION_USER_AGENT => { s.agent = text(); return 1 }
            WINHTTP_OPTION_USERNAME => { s.user = text(); return 1 }
            WINHTTP_OPTION_PASSWORD => { s.pass = text(); return 1 }
            WINHTTP_OPTION_PROXY_USERNAME => { let p = s.how.proxy_sign.split_once(':').map_or(String::new(), |p| p.1.into()); s.how.proxy_sign = format!("{}:{p}", text()); return 1 }
            WINHTTP_OPTION_PROXY_PASSWORD => { let u = s.how.proxy_sign.split(':').next().unwrap_or("").to_string(); s.how.proxy_sign = format!("{u}:{}", text()); return 1 }
            // (none to show is fine; one to show isn't here)
            WINHTTP_OPTION_CLIENT_CERT_CONTEXT => { if at == 0 { return 1 } set_error(ERROR_NOT_SUPPORTED); return 0 }
            WINHTTP_OPTION_CONTEXT_VALUE => { if at == 0 || (n as usize) < room::word() { set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } s.with = room::get(at); return 1 }
            WINHTTP_OPTION_PROXY => { let p = Is(at, "WINHTTP_PROXY_INFO"); s.how.through = net::through(p.four("dwAccessType"), text_w(p.word("lpszProxy"), u32::MAX), text_w(p.word("lpszProxyBypass"), u32::MAX), WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY); return 1 }
            _ => {}
        }
        if at == 0 || n < 4 { set_error(ERROR_INSUFFICIENT_BUFFER); return 0 }
        let v = *(at as *const u32);
        match what {
            WINHTTP_OPTION_SECURITY_FLAGS => { if x.what != What::Request { set_error(ERROR_WINHTTP_INCORRECT_HANDLE_TYPE); return 0 } s.overlook = v; }
            WINHTTP_OPTION_SECURE_PROTOCOLS => { let (a, b) = (v & WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 != 0, v & WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3 != 0); if !a && !b { set_error(ERROR_INVALID_PARAMETER); return 0 } (s.how.old, s.how.new) = (a, b); }
            WINHTTP_OPTION_CONNECT_TIMEOUT => s.how.connect = net::ms(v),
            WINHTTP_OPTION_SEND_TIMEOUT => s.how.send = net::ms(v),
            WINHTTP_OPTION_RECEIVE_TIMEOUT | WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT => s.how.receive = net::ms(v),
            WINHTTP_OPTION_REDIRECT_POLICY => { s.follow = v != WINHTTP_OPTION_REDIRECT_POLICY_NEVER; s.to_plain = v == WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS; }
            WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS => s.most = v,
            WINHTTP_OPTION_DISABLE_FEATURE => { if v & WINHTTP_DISABLE_COOKIES != 0 { s.cookies = false; } if v & WINHTTP_DISABLE_REDIRECTS != 0 { s.follow = false; } if v & WINHTTP_DISABLE_KEEP_ALIVE != 0 { s.keep = false; } }
            WINHTTP_OPTION_ENABLE_FEATURE => if v & WINHTTP_ENABLE_SSL_REVOCATION != 0 { net::revoke(&mut s); },
            WINHTTP_OPTION_IGNORE_CERT_REVOCATION_OFFLINE => if v != 0 { s.how.rules.overlook |= CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION; },
            WINHTTP_OPTION_DECOMPRESSION => s.unpack = v & (WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE) != 0,
            // (how it goes about it inside, or a newer way that's only used when both can: nothing a program would notice)
            WINHTTP_OPTION_RESOLVE_TIMEOUT | WINHTTP_OPTION_CONNECT_RETRIES | WINHTTP_OPTION_READ_BUFFER_SIZE | WINHTTP_OPTION_WRITE_BUFFER_SIZE | WINHTTP_OPTION_MAX_CONNS_PER_SERVER | WINHTTP_OPTION_MAX_CONNS_PER_1_0_SERVER | WINHTTP_OPTION_AUTOLOGON_POLICY | WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL | WINHTTP_OPTION_IPV6_FAST_FALLBACK | WINHTTP_OPTION_TCP_KEEPALIVE | WINHTTP_OPTION_HTTP2_KEEPALIVE | WINHTTP_OPTION_DISABLE_SECURE_PROTOCOL_FALLBACK | WINHTTP_OPTION_DISABLE_STREAM_QUEUE | WINHTTP_OPTION_ASSURED_NON_BLOCKING_CALLBACKS | WINHTTP_OPTION_MAX_RESPONSE_DRAIN_SIZE | WINHTTP_OPTION_REQUEST_PRIORITY | WINHTTP_OPTION_TLS_FALSE_START => {}
            _ => { set_error(ERROR_WINHTTP_INVALID_OPTION); return 0 }
        }
        1
    }
    fn WinHttpQueryOption(h: usize, what: u32, to: usize, n: *mut u32) -> i32 {
        let Some(x) = net::get(h) else { set_error(ERROR_INVALID_HANDLE); return 0 };
        let s = x.set.lock().unwrap().clone();
        let four = |v: u32| net::fixed(&v.to_le_bytes(), to, n);
        let word = |v: usize| net::fixed(&v.to_le_bytes()[..room::word()], to, n);
        match what {
            WINHTTP_OPTION_URL => net::into_room(&x.url().whole(), true, to, n),
            WINHTTP_OPTION_USER_AGENT => net::into_room(&s.agent, true, to, n),
            WINHTTP_OPTION_USERNAME => net::into_room(&s.user, true, to, n),
            WINHTTP_OPTION_CONTEXT_VALUE => word(s.with),
            WINHTTP_OPTION_PARENT_HANDLE => word(x.up.as_ref().map_or(0, |u| u.h)),
            WINHTTP_OPTION_CALLBACK => word(s.call),
            WINHTTP_OPTION_HANDLE_TYPE => four(match x.what { What::Session => WINHTTP_HANDLE_TYPE_SESSION, What::Server => WINHTTP_HANDLE_TYPE_CONNECT, What::Request => WINHTTP_HANDLE_TYPE_REQUEST }),
            WINHTTP_OPTION_SECURITY_FLAGS => { let k = x.shown.lock().unwrap().1; four(s.overlook | if x.what == What::Request && x.ask.lock().unwrap().2 { SECURITY_FLAG_SECURE } else { 0 } | if k >= 128 { SECURITY_FLAG_STRENGTH_STRONG } else { 0 }) }
            WINHTTP_OPTION_SECURITY_KEY_BITNESS => four(x.shown.lock().unwrap().1),
            WINHTTP_OPTION_CONNECT_TIMEOUT => four(net::ms_of(s.how.connect)),
            WINHTTP_OPTION_SEND_TIMEOUT => four(net::ms_of(s.how.send)),
            WINHTTP_OPTION_RECEIVE_TIMEOUT | WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT => four(net::ms_of(s.how.receive)),
            WINHTTP_OPTION_REDIRECT_POLICY => four(if !s.follow { WINHTTP_OPTION_REDIRECT_POLICY_NEVER } else if s.to_plain { WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS } else { WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP }),
            WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS => four(s.most),
            WINHTTP_OPTION_HTTP_PROTOCOL_USED => four(0),
            WINHTTP_OPTION_SERVER_CERT_CONTEXT => {
                if (*n as usize) < room::word() || to == 0 { *n = room::word() as u32; set_error(ERROR_INSUFFICIENT_BUFFER); return 0 }
                let c = x.shown.lock().unwrap().0.clone();
                let Some(c) = c else { set_error(ERROR_WINHTTP_INCORRECT_HANDLE_STATE); return 0 };
                word(certs::shown(&c.certs))
            }
            WINHTTP_OPTION_PROXY => { let need = room::long("WINHTTP_PROXY_INFO") as u32; if to == 0 || *n < need { *n = need; set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } *n = need; proxy_out(to, match s.how.through { Through::Named(a, b) => Some((a, b)), Through::System => http::system_proxy(), Through::Direct => None }); 1 }
            _ => { set_error(ERROR_WINHTTP_INVALID_OPTION); 0 }
        }
    }

    fn WinHttpGetDefaultProxyConfiguration(to: usize) -> i32 { proxy_out(to, http::system_proxy()); 1 }
    fn WinHttpGetIEProxyConfigForCurrentUser(to: usize) -> i32 {
        let p = Is(to, "WINHTTP_CURRENT_USER_IE_PROXY_CONFIG");
        let (a, b) = http::system_proxy().unwrap_or_default();
        p.set_four("fAutoDetect", 0);
        p.set_word("lpszAutoConfigUrl", 0);
        p.set_word("lpszProxy", net::handed(&a));
        p.set_word("lpszProxyBypass", net::handed(&b));
        1
    }
    // (finding one by a script in the network isn't here: as in a network that has none)
    fn WinHttpGetProxyForUrl(h: usize, url: *const u16, how: usize, to: usize) -> i32 { set_error(ERROR_WINHTTP_AUTODETECTION_FAILED); 0 }
    fn WinHttpDetectAutoProxyConfigUrl(how: u32, to: usize) -> i32 { set_error(ERROR_WINHTTP_AUTODETECTION_FAILED); 0 }

    fn WinHttpCrackUrl(t: usize, n: u32, flags: u32, to: usize) -> i32 { net::cracked(&text_w(t, if n == 0 { u32::MAX } else { n }), t, true, to, SCHEMES, "URL_COMPONENTS") }
    fn WinHttpCreateUrl(from: usize, flags: u32, to: *mut u16, n: *mut u32) -> i32 { let Some(t) = net::joined(from, true, SCHEMES, "URL_COMPONENTS") else { set_error(ERROR_INVALID_PARAMETER); return 0 }; let t = w(&if flags & ICU_ESCAPE != 0 { http::escaped(&t) } else { t }); if to.is_null() || (*n as usize) < t.len() + 1 { *n = t.len() as u32 + 1; set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } *n = put(&t, to, t.len() + 1); 1 }
    fn WinHttpTimeFromSystemTime(st: *const [u16; 8], to: *mut u16) -> i32 { put(&w(&net::written(st)), to, 40); 1 }
    fn WinHttpTimeToSystemTime(t: *const u16, to: *mut [u16; 8]) -> i32 { match http::when(&wide(t)) { Some(t) => { *to = net::moment(t); 1 } None => { set_error(ERROR_INVALID_PARAMETER); 0 } } }
}
