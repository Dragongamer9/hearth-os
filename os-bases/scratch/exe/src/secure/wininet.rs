//! wininet.dll and urlmon.dll's downloads: how installers and older programs get something from the network.
use std::{io::Write, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc}};

use super::{http::{self, fault, Did, Fault, Url}, net::{self, no, Hand, Set, What}, room::{self, text_a, text_w, Is}};
use crate::{facts::*, old, path, win::*};

const SCHEMES: [u32; 3] = [INTERNET_SCHEME_HTTP, INTERNET_SCHEME_HTTPS, INTERNET_SCHEME_FTP];
fn of(h: usize, what: What) -> Option<Arc<Hand>> { match net::get(h) { Some(x) if x.what == what => Some(x), Some(_) => { set_error(ERROR_WINHTTP_INCORRECT_HANDLE_TYPE); None } None => { set_error(ERROR_INVALID_HANDLE); None } } }
fn wants_later(x: &Hand) -> bool { let s = x.set.lock().unwrap(); s.later && s.with != 0 && s.call != 0 }
/// What a program says with INTERNET_FLAG_… when it asks.
fn flags(s: &mut Set, f: u32) {
    let has = |b: u32| f & b != 0;
    if has(INTERNET_FLAG_NO_AUTO_REDIRECT) { s.follow = false; }
    if has(INTERNET_FLAG_NO_COOKIES) { s.cookies = false; }
    if has(INTERNET_FLAG_IGNORE_REDIRECT_TO_HTTP) { s.to_plain = true; }
    s.overlook |= f & (INTERNET_FLAG_IGNORE_CERT_CN_INVALID | INTERNET_FLAG_IGNORE_CERT_DATE_INVALID);
}
fn session(agent: String, kind: u32, proxy: String, not: String, f: u32) -> usize { let mut s = Set { agent, later: f & INTERNET_FLAG_ASYNC != 0, wants: u32::MAX, ..Set::default() }; s.how.through = net::through(kind, proxy, not, INTERNET_OPEN_TYPE_PROXY, INTERNET_OPEN_TYPE_DIRECT); net::top(What::Session, s, jar()).h }
fn server(h: usize, name: String, port: u16, user: String, pass: String, service: u32, with: usize) -> usize {
    let Some(s) = of(h, What::Session) else { return 0 };
    // (files of their own way, ftp, and gopher: not here)
    if service != INTERNET_SERVICE_HTTP { set_error(ERROR_WINHTTP_UNRECOGNIZED_SCHEME); return 0 }
    if name.is_empty() || name.contains(['/', ' ', '@']) { set_error(ERROR_WINHTTP_INVALID_URL); return 0 }
    let mut set = s.set.lock().unwrap().clone();
    (set.user, set.pass, set.with) = (user, pass, with);
    let c = net::new(What::Server, Some(s), set);
    *c.place.lock().unwrap() = (name, port);
    c.h
}
fn request(h: usize, verb: String, object: String, version: String, from: String, kinds: Vec<String>, f: u32, with: usize) -> Option<Arc<Hand>> {
    let c = of(h, What::Server)?;
    let secret = f & INTERNET_FLAG_SECURE != 0;
    { let mut p = c.place.lock().unwrap(); if p.1 == 0 { p.1 = if secret { 443 } else { 80 }; } }
    let mut set = c.set.lock().unwrap().clone();
    set.with = with;
    flags(&mut set, f);
    let r = net::new(What::Request, Some(c), set);
    *r.ask.lock().unwrap() = (if verb.is_empty() { "GET".into() } else { verb }, if object.starts_with('/') || object == "*" { object } else { format!("/{object}") }, secret, if version.is_empty() { "HTTP/1.1".into() } else { version.to_uppercase() });
    let mut l = Vec::new();
    if !from.is_empty() { l.push(("Referer".to_string(), from)); }
    if !kinds.is_empty() { l.push(("Accept".into(), kinds.join(", "))); }
    if f & (INTERNET_FLAG_RELOAD | INTERNET_FLAG_PRAGMA_NOCACHE) != 0 { l.push(("Cache-Control".into(), "no-cache".into())); }
    *r.lines.lock().unwrap() = l;
    Some(r)
}
unsafe fn list(at: usize, wide_ones: bool) -> Vec<String> { if at == 0 { return Vec::new() } (0..).map(|i| room::get(at + i * room::word())).take_while(|p| *p != 0).map(|p| if wide_ones { text_w(p, u32::MAX) } else { text_a(p, u32::MAX) }).collect() }
/// It's over: what came of it, for a program that didn't wait.
unsafe fn over(x: &Hand, result: usize, e: u32) { let r = Is(old::malloc(room::long("INTERNET_ASYNC_RESULT")), "INTERNET_ASYNC_RESULT"); r.set_word("dwResult", result); r.set_four("dwError", e); x.say(INTERNET_STATUS_REQUEST_COMPLETE, r.0, room::long(r.1) as u32); room::free(r.0); }
fn moved(x: &Hand, to: &str) { let v: Vec<u8> = w(to).into_iter().chain([0]).flat_map(u16::to_le_bytes).collect(); unsafe { x.say(INTERNET_STATUS_REDIRECT, v.as_ptr() as usize, v.len() as u32 / 2) } }
fn sending(x: &Hand) { unsafe { x.say(INTERNET_STATUS_SENDING_REQUEST, 0, 0) } }
fn ask(x: &Hand, b: &[u8]) -> Did<()> { x.send(b, None, &sending)?; x.receive(&sending, &moved) }
unsafe fn send(h: usize, lines: String, body: usize, n: u32) -> i32 {
    let Some(x) = of(h, What::Request) else { return 0 };
    if !lines.trim().is_empty() { if let Err(f) = x.add(&lines, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE) { return no(f, 0) } }
    let b = room::slice(body, n as usize).to_vec();
    if wants_later(&x) { x.later(move |x| { let r = ask(x, &b); unsafe { over(x, r.is_ok() as usize, r.err().map_or(0, |f| f.code)) } }); set_error(ERROR_IO_PENDING); return 0 }
    ask(&x, &b).map_or_else(|f| no(f, 0), |_| 1)
}
/// A whole address at once.
unsafe fn open(h: usize, url: &str, lines: &str, f: u32, with: usize) -> usize {
    let Some(s) = of(h, What::Session) else { return 0 };
    let Some(u) = Url::of(url) else { set_error(if url.contains("://") { ERROR_WINHTTP_INVALID_URL } else { ERROR_WINHTTP_UNRECOGNIZED_SCHEME }); return 0 };
    if !matches!(u.scheme.as_str(), "http" | "https") { set_error(ERROR_WINHTTP_UNRECOGNIZED_SCHEME); return 0 }
    let c = server(s.h, u.host.clone(), u.port, u.user.clone(), u.pass.clone(), INTERNET_SERVICE_HTTP, with);
    let Some(r) = request(c, String::new(), format!("{}{}", if u.path.is_empty() { "/" } else { &u.path }, u.extra), String::new(), String::new(), Vec::new(), f & !INTERNET_FLAG_SECURE | if u.secret() { INTERNET_FLAG_SECURE } else { 0 }, with) else { return 0 };
    // (its handle is the only one the program has: the server's goes with it)
    net::close(c, 0);
    if !lines.trim().is_empty() { if let Err(e) = r.add(lines, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE) { net::close(r.h, 0); return no(e, 0) } }
    if wants_later(&r) {
        r.later(|r| unsafe {
            let a = Is(old::malloc(room::long("INTERNET_ASYNC_RESULT")), "INTERNET_ASYNC_RESULT");
            a.set_word("dwResult", r.h);
            a.set_four("dwError", 0);
            r.say(INTERNET_STATUS_HANDLE_CREATED, a.0, room::long(a.1) as u32);
            room::free(a.0);
            match ask(r, &[]) { Ok(()) => over(r, r.h, 0), Err(f) => over(r, 0, f.code) }
        });
        set_error(ERROR_IO_PENDING);
        return 0
    }
    match ask(&r, &[]) { Ok(()) => r.h, Err(f) => { net::close(r.h, 0); no(f, 0) } }
}
unsafe fn query(h: usize, level: u32, name: String, wide_ones: bool, to: usize, n: *mut u32, index: *mut u32) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; let mut i = if index.is_null() { 0 } else { *index }; match net::told(&x, level, &name, &mut i) { Ok(t) => { let r = net::told_into(t, wide_ones, to, n); if r != 0 && !index.is_null() { *index = i; } r } Err(f) => no(f, 0) } }
unsafe fn read(x: &Hand, to: usize, n: usize) -> Did<usize> { let b = if to == 0 { &mut [] } else { std::slice::from_raw_parts_mut(to as *mut u8, n) }; let mut all = 0; while all < b.len() { let k = x.here(|a, p| a.read(&mut b[all..], p))?; all += k; if k == 0 { break } } Ok(all) }

unsafe fn set(h: usize, what: u32, at: usize, n: u32, wide_ones: bool) -> i32 {
    // (that something has changed for everybody: we look each time anyway)
    if h == 0 { return if matches!(what, INTERNET_OPTION_SETTINGS_CHANGED | INTERNET_OPTION_REFRESH | INTERNET_OPTION_PROXY_SETTINGS_CHANGED | INTERNET_OPTION_MAX_CONNS_PER_SERVER | INTERNET_OPTION_MAX_CONNS_PER_1_0_SERVER | INTERNET_OPTION_SUPPRESS_BEHAVIOR) { 1 } else { set_error(ERROR_WINHTTP_INVALID_OPTION); 0 } }
    let Some(x) = net::get(h) else { set_error(ERROR_INVALID_HANDLE); return 0 };
    let mut s = x.set.lock().unwrap();
    let text = || if wide_ones { text_w(at, if n == 0 { u32::MAX } else { n }) } else { text_a(at, if n == 0 { u32::MAX } else { n }) };
    match what {
        INTERNET_OPTION_USER_AGENT => { s.agent = text(); return 1 }
        INTERNET_OPTION_USERNAME => { s.user = text(); return 1 }
        INTERNET_OPTION_PASSWORD => { s.pass = text(); return 1 }
        INTERNET_OPTION_PROXY_USERNAME => { let p = s.how.proxy_sign.split_once(':').map_or(String::new(), |p| p.1.into()); s.how.proxy_sign = format!("{}:{p}", text()); return 1 }
        INTERNET_OPTION_PROXY_PASSWORD => { let u = s.how.proxy_sign.split(':').next().unwrap_or("").to_string(); s.how.proxy_sign = format!("{u}:{}", text()); return 1 }
        INTERNET_OPTION_CONTEXT_VALUE if at != 0 => { s.with = room::get(at); return 1 }
        // (what it says here is in the Western letters, also in the other kind)
        INTERNET_OPTION_PROXY if at != 0 => { let p = Is(at, "INTERNET_PROXY_INFO"); let t = |n: &str| { let q = p.word(n); if wide_ones { text_w(q, u32::MAX) } else { text_a(q, u32::MAX) } }; s.how.through = net::through(p.four("dwAccessType"), t("lpszProxy"), t("lpszProxyBypass"), INTERNET_OPEN_TYPE_PROXY, INTERNET_OPEN_TYPE_DIRECT); return 1 }
        INTERNET_OPTION_SETTINGS_CHANGED | INTERNET_OPTION_REFRESH | INTERNET_OPTION_IGNORE_OFFLINE | INTERNET_OPTION_RESET_URLCACHE_SESSION | INTERNET_OPTION_END_BROWSER_SESSION => return 1,
        _ => {}
    }
    if at == 0 || n < 4 { set_error(ERROR_INTERNET_BAD_OPTION_LENGTH); return 0 }
    let v = *(at as *const u32);
    match what {
        INTERNET_OPTION_SECURITY_FLAGS => s.overlook = v,
        INTERNET_OPTION_CONNECT_TIMEOUT => s.how.connect = net::ms(v),
        INTERNET_OPTION_CONTROL_SEND_TIMEOUT | INTERNET_OPTION_DATA_SEND_TIMEOUT => s.how.send = net::ms(v),
        INTERNET_OPTION_CONTROL_RECEIVE_TIMEOUT | INTERNET_OPTION_DATA_RECEIVE_TIMEOUT => s.how.receive = net::ms(v),
        INTERNET_OPTION_HTTP_DECODING => s.unpack = v != 0,
        INTERNET_OPTION_CONNECT_RETRIES | INTERNET_OPTION_READ_BUFFER_SIZE | INTERNET_OPTION_WRITE_BUFFER_SIZE | INTERNET_OPTION_MAX_CONNS_PER_SERVER | INTERNET_OPTION_MAX_CONNS_PER_1_0_SERVER | INTERNET_OPTION_ENABLE_HTTP_PROTOCOL | INTERNET_OPTION_SUPPRESS_BEHAVIOR | INTERNET_OPTION_ERROR_MASK => {}
        _ => { set_error(ERROR_WINHTTP_INVALID_OPTION); return 0 }
    }
    1
}
unsafe fn asked(h: usize, what: u32, to: usize, n: *mut u32, wide_ones: bool) -> i32 {
    let four = |v: u32| net::fixed(&v.to_le_bytes(), to, n);
    let word = |v: usize| net::fixed(&v.to_le_bytes()[..room::word()], to, n);
    match what {
        INTERNET_OPTION_CONNECTED_STATE => return four(INTERNET_STATE_CONNECTED),
        INTERNET_OPTION_PER_CONNECTION_OPTION => {
            let l = Is(to, "INTERNET_PER_CONN_OPTION_LISTW");
            let p = http::system_proxy();
            for i in 0..l.four("dwOptionCount") as usize {
                let o = Is(l.word("pOptions") + i * room::long("INTERNET_PER_CONN_OPTIONW"), "INTERNET_PER_CONN_OPTIONW");
                let v = Is(o.at("Value"), "INTERNET_PER_CONN_OPTIONW_0");
                let text = |t: &str| if wide_ones { net::handed(t) } else if t.is_empty() { 0 } else { let m = crate::k32::LocalAlloc(0, t.len() + 1) as usize; put(t.as_bytes(), m as *mut u8, t.len() + 1); m };
                match o.four("dwOption") { INTERNET_PER_CONN_FLAGS | INTERNET_PER_CONN_FLAGS_UI => v.set_four("dwValue", PROXY_TYPE_DIRECT | if p.is_some() { PROXY_TYPE_PROXY } else { 0 }), INTERNET_PER_CONN_PROXY_SERVER => v.set_word("pszValue", p.as_ref().map_or(0, |p| text(&p.0))), INTERNET_PER_CONN_PROXY_BYPASS => v.set_word("pszValue", p.as_ref().map_or(0, |p| text(&p.1))), INTERNET_PER_CONN_AUTOCONFIG_URL => v.set_word("pszValue", 0), _ => { l.set_four("dwOptionError", i as u32); set_error(ERROR_INVALID_PARAMETER); return 0 } }
            }
            return 1
        }
        _ => {}
    }
    let Some(x) = net::get(h) else { set_error(if h == 0 { ERROR_WINHTTP_INVALID_OPTION } else { ERROR_INVALID_HANDLE }); return 0 };
    let s = x.set.lock().unwrap().clone();
    match what {
        INTERNET_OPTION_URL => net::into_room(&x.url().whole(), wide_ones, to, n),
        INTERNET_OPTION_USER_AGENT => net::into_room(&s.agent, wide_ones, to, n),
        INTERNET_OPTION_USERNAME => net::into_room(&s.user, wide_ones, to, n),
        INTERNET_OPTION_CONTEXT_VALUE => word(s.with),
        INTERNET_OPTION_PARENT_HANDLE => word(x.up.as_ref().map_or(0, |u| u.h)),
        INTERNET_OPTION_HANDLE_TYPE => four(match x.what { What::Session => INTERNET_HANDLE_TYPE_INTERNET, What::Server => INTERNET_HANDLE_TYPE_CONNECT_HTTP, What::Request => INTERNET_HANDLE_TYPE_HTTP_REQUEST }),
        INTERNET_OPTION_SECURITY_FLAGS => { let k = x.shown.lock().unwrap().1; four(s.overlook | if x.what == What::Request && x.ask.lock().unwrap().2 { SECURITY_FLAG_SECURE } else { 0 } | if k >= 128 { SECURITY_FLAG_STRENGTH_STRONG } else { 0 }) }
        INTERNET_OPTION_SECURITY_KEY_BITNESS => four(x.shown.lock().unwrap().1),
        INTERNET_OPTION_CONNECT_TIMEOUT => four(net::ms_of(s.how.connect)),
        INTERNET_OPTION_CONTROL_SEND_TIMEOUT | INTERNET_OPTION_DATA_SEND_TIMEOUT => four(net::ms_of(s.how.send)),
        INTERNET_OPTION_CONTROL_RECEIVE_TIMEOUT | INTERNET_OPTION_DATA_RECEIVE_TIMEOUT => four(net::ms_of(s.how.receive)),
        INTERNET_OPTION_REQUEST_FLAGS => four(0),
        _ => { set_error(ERROR_WINHTTP_INVALID_OPTION); 0 }
    }
}
/// Counted in letters: with its end when it doesn't fit, without when it does.
unsafe fn letters(t: &str, wide_ones: bool, to: usize, n: *mut u32) -> i32 { let k = if wide_ones { w(t).len() } else { t.len() }; if to == 0 || (*n as usize) < k + 1 { *n = k as u32 + 1; set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } if wide_ones { put(&w(t), to as *mut u16, k + 1); } else { put(t.as_bytes(), to as *mut u8, k + 1); } *n = k as u32; 1 }
fn combined(base: &str, to: &str, f: u32) -> Option<String> { let t = Url::of(base)?.then(to)?.whole(); Some(if f & ICU_NO_ENCODE != 0 { t } else { http::escaped(&t) }) }
fn clean(t: &str, f: u32) -> Option<String> { let u = Url::of(t)?; let t = Url { path: String::new(), extra: String::new(), ..u.clone() }.then(&format!("{}{}", if u.path.is_empty() { "/" } else { &u.path }, u.extra))?.whole(); Some(if f & ICU_NO_ENCODE != 0 { t } else { http::escaped(&t) }) }
/// The cookies are the whole program's, whichever session they came in.
fn jar() -> Arc<http::Jar> { static J: std::sync::OnceLock<Arc<http::Jar>> = std::sync::OnceLock::new(); J.get_or_init(Default::default).clone() }
fn connected(f: *mut u32) -> i32 {
    let there = std::fs::read_to_string("/proc/net/route").is_ok_and(|t| t.lines().skip(1).any(|l| !l.starts_with("lo"))) || std::fs::read_to_string("/proc/net/ipv6_route").is_ok_and(|t| t.lines().any(|l| l.starts_with("00000000000000000000000000000000 00") && !l.trim_end().ends_with(" lo")));
    if !f.is_null() { unsafe { *f = if there { INTERNET_CONNECTION_LAN } else { INTERNET_CONNECTION_OFFLINE } | if http::system_proxy().is_some() { INTERNET_CONNECTION_PROXY } else { 0 }; } }
    if !there { set_error(0); }
    there as i32
}
unsafe fn check(url: String) -> i32 {
    let s = session("".into(), INTERNET_OPEN_TYPE_PRECONFIG, String::new(), String::new(), 0);
    let r = open(s, if url.is_empty() { "https://www.microsoft.com/" } else { &url }, "", INTERNET_FLAG_NO_AUTO_REDIRECT, 0);
    let e = last_error();
    if r != 0 { net::close(r, 0); }
    net::close(s, 0);
    if r == 0 { set_error(e); 0 } else { 1 }
}

// ---- urlmon: one file, and where it goes
fn for_com(f: &Fault) -> i32 { match f.code { ERROR_WINHTTP_NAME_NOT_RESOLVED => INET_E_RESOURCE_NOT_FOUND, ERROR_WINHTTP_CANNOT_CONNECT => INET_E_CANNOT_CONNECT, ERROR_WINHTTP_TIMEOUT => INET_E_CONNECTION_TIMEOUT, ERROR_WINHTTP_INVALID_URL | ERROR_WINHTTP_UNRECOGNIZED_SCHEME => INET_E_INVALID_URL, ERROR_WINHTTP_REDIRECT_FAILED => INET_E_REDIRECT_FAILED, ERROR_WINHTTP_OPERATION_CANCELLED => E_ABORT, _ if f.shown.is_some() => INET_E_INVALID_CERTIFICATE, _ => INET_E_DOWNLOAD_FAILURE } }
/// Tells the program's own object how far it is. Gives false when it wants to stop.
unsafe fn tell(object: usize, done: u64, all: u64, what: u32, text: &str) -> bool {
    if object == 0 { return true }
    let t: Vec<u16> = w(text).into_iter().chain([0]).collect();
    ask!(object, at::IBindStatusCallback_OnProgress, (u32, u32, u32, *const u16) -> i32, done.min(u32::MAX as u64) as u32, all.min(u32::MAX as u64) as u32, what, t.as_ptr()) != E_ABORT
}
unsafe fn download(url: &str, to: &std::path::Path, object: usize) -> i32 {
    // (beside where it goes, and only put in its place when all of it is there: half a file is never taken for the whole one)
    static N: AtomicU32 = AtomicU32::new(0);
    let part = to.with_file_name(format!("{}.{}-{}.part", to.file_name().unwrap_or_default().to_string_lossy(), std::process::id(), N.fetch_add(1, SeqCst)));
    let Ok(mut f) = std::fs::File::create(&part) else { return INET_E_DOWNLOAD_FAILURE };
    let r = fetched(url, &mut f, object);
    drop(f);
    if r == S_OK && std::fs::rename(&part, to).is_ok() { tell(object, 1, 1, BINDSTATUS_ENDDOWNLOADDATA, url); return S_OK }
    let _ = std::fs::remove_file(&part);
    if r == S_OK { INET_E_DOWNLOAD_FAILURE } else { r }
}
unsafe fn fetched(url: &str, f: &mut std::fs::File, object: usize) -> i32 {
    let Some(u) = Url::of(url) else { return INET_E_INVALID_URL };
    if u.scheme == "file" { let p = path::real(&u.path.trim_start_matches('/').replace("%20", " ")); return match std::fs::File::open(p).and_then(|mut a| std::io::copy(&mut a, f)) { Ok(_) => S_OK, Err(_) => INET_E_OBJECT_NOT_FOUND } }
    if !matches!(u.scheme.as_str(), "http" | "https") { return INET_E_UNKNOWN_PROTOCOL }
    if !tell(object, 0, 0, BINDSTATUS_CONNECTING, &u.host) { return E_ABORT }
    let mut s = Set { agent: AGENT.into(), unpack: true, to_plain: true, ..Set::default() };
    (s.user, s.pass) = (u.user.clone(), u.pass.clone());
    let c = net::top(What::Server, s, jar());
    *c.place.lock().unwrap() = (u.host.clone(), u.port);
    let r = request(c.h, String::new(), format!("{}{}", if u.path.is_empty() { "/" } else { &u.path }, u.extra), String::new(), String::new(), vec!["*/*".into()], if u.secret() { INTERNET_FLAG_SECURE } else { 0 }, 0);
    let end = (|| -> Did<i32> {
        let Some(r) = &r else { return Err(fault(ERROR_WINHTTP_INTERNAL_ERROR)) };
        ask(r, &[])?;
        let (status, all) = r.here(|a, _| Ok((a.status, http::header(&a.lines, "content-length").and_then(|n| n.parse().ok()).unwrap_or(0u64))))?;
        if status >= 500 { return Ok(INET_E_DOWNLOAD_FAILURE) }
        if status >= 400 { return Ok(if matches!(status, 401 | 407) { INET_E_AUTHENTICATION_REQUIRED } else { INET_E_OBJECT_NOT_FOUND }) }
        if !tell(object, 0, all, BINDSTATUS_BEGINDOWNLOADDATA, url) { return Ok(E_ABORT) }
        let (mut b, mut did) = (vec![0u8; 65536], 0u64);
        loop {
            let n = r.here(|a, p| a.read(&mut b, p))?;
            if n == 0 { return Ok(S_OK) }
            if f.write_all(&b[..n]).is_err() { return Ok(INET_E_DOWNLOAD_FAILURE) }
            did += n as u64;
            if !tell(object, did, all.max(did), BINDSTATUS_DOWNLOADINGDATA, url) { return Ok(E_ABORT) }
        }
    })();
    if let Some(r) = r { net::close(r.h, 0); }
    net::close(c.h, 0);
    end.unwrap_or_else(|f| for_com(&f))
}
const AGENT: &str = "Mozilla/4.0 (compatible; MSIE 7.0; Windows NT 10.0; Win64; x64; Trident/7.0)";
/// A place of its own for each address.
fn kept_at(url: &str) -> std::path::PathBuf { let h = super::certs::hash(CALG_SHA_256, url.as_bytes()).unwrap_or_default(); let dir = path::real(&format!("C:\\Users\\{}\\AppData\\Local\\Microsoft\\Windows\\INetCache\\IE\\{}", path::places().user, h[..8].iter().map(|b| format!("{b:02X}")).collect::<String>())); let _ = std::fs::create_dir_all(&dir); let n: String = Url::of(url).map_or(String::new(), |u| u.path.rsplit('/').next().unwrap_or("").chars().map(|c| if c.is_alphanumeric() || "._- ".contains(c) { c } else { '_' }).take(100).collect()); dir.join(if n.trim_matches(['.', ' ']).is_empty() { "index.htm".into() } else { n }) }

win! {
    fn InternetOpenW(agent: *const u16, kind: u32, proxy: *const u16, not: *const u16, f: u32) -> usize { session(wide(agent), kind, wide(proxy), wide(not), f) }
    fn InternetOpenA(agent: *const u8, kind: u32, proxy: *const u8, not: *const u8, f: u32) -> usize { session(narrow(agent), kind, narrow(proxy), narrow(not), f) }
    fn InternetConnectW(h: usize, name: *const u16, port: u16, user: *const u16, pass: *const u16, service: u32, f: u32, with: usize) -> usize { server(h, wide(name), port, wide(user), wide(pass), service, with) }
    fn InternetConnectA(h: usize, name: *const u8, port: u16, user: *const u8, pass: *const u8, service: u32, f: u32, with: usize) -> usize { server(h, narrow(name), port, narrow(user), narrow(pass), service, with) }
    fn HttpOpenRequestW(h: usize, verb: *const u16, object: *const u16, version: *const u16, from: *const u16, kinds: usize, f: u32, with: usize) -> usize { request(h, wide(verb), wide(object), wide(version), wide(from), list(kinds, true), f, with).map_or(0, |r| r.h) }
    fn HttpOpenRequestA(h: usize, verb: *const u8, object: *const u8, version: *const u8, from: *const u8, kinds: usize, f: u32, with: usize) -> usize { request(h, narrow(verb), narrow(object), narrow(version), narrow(from), list(kinds, false), f, with).map_or(0, |r| r.h) }
    fn HttpAddRequestHeadersW(h: usize, t: usize, n: u32, how: u32) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; x.add(&text_w(t, n), how).map_or_else(|f| no(f, 0), |_| 1) }
    fn HttpAddRequestHeadersA(h: usize, t: usize, n: u32, how: u32) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; x.add(&text_a(t, n), how).map_or_else(|f| no(f, 0), |_| 1) }
    fn HttpSendRequestW(h: usize, t: usize, n: u32, b: usize, k: u32) -> i32 { send(h, text_w(t, n), b, k) }
    fn HttpSendRequestA(h: usize, t: usize, n: u32, b: usize, k: u32) -> i32 { send(h, text_a(t, n), b, k) }
    // (piece by piece: first how much it will be, then the pieces, then it's asked what the server says)
    fn HttpSendRequestExW(h: usize, b: usize, out: usize, f: u32, with: usize) -> i32 { begin(h, b, true) }
    fn HttpSendRequestExA(h: usize, b: usize, out: usize, f: u32, with: usize) -> i32 { begin(h, b, false) }
    fn InternetWriteFile(h: usize, b: usize, n: u32, did: *mut u32) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; match x.give(room::slice(b, n as usize)) { Ok(()) => { *did = n; 1 } Err(f) => no(f, 0) } }
    fn HttpEndRequestW(h: usize, b: usize, f: u32, with: usize) -> i32 {
        let Some(x) = of(h, What::Request) else { return 0 };
        if wants_later(&x) { x.later(|x| { let r = x.receive(&sending, &moved); unsafe { over(x, r.is_ok() as usize, r.err().map_or(0, |f| f.code)) } }); set_error(ERROR_IO_PENDING); return 0 }
        x.receive(&sending, &moved).map_or_else(|f| no(f, 0), |_| 1)
    }
    fn HttpEndRequestA(h: usize, b: usize, f: u32, with: usize) -> i32 { HttpEndRequestW(h, b, f, with) }
    fn HttpQueryInfoW(h: usize, level: u32, to: usize, n: *mut u32, index: *mut u32) -> i32 { let name = if level & 0xffff == WINHTTP_QUERY_CUSTOM { text_w(to, u32::MAX) } else { String::new() }; query(h, level, name, true, to, n, index) }
    fn HttpQueryInfoA(h: usize, level: u32, to: usize, n: *mut u32, index: *mut u32) -> i32 { let name = if level & 0xffff == WINHTTP_QUERY_CUSTOM { text_a(to, u32::MAX) } else { String::new() }; query(h, level, name, false, to, n, index) }
    fn InternetOpenUrlW(h: usize, url: *const u16, t: usize, n: u32, f: u32, with: usize) -> usize { open(h, &wide(url), &text_w(t, n), f, with) }
    fn InternetOpenUrlA(h: usize, url: *const u8, t: usize, n: u32, f: u32, with: usize) -> usize { open(h, &narrow(url), &text_a(t, n), f, with) }
    fn InternetReadFile(h: usize, to: usize, n: u32, did: *mut u32) -> i32 { *did = 0; let Some(x) = of(h, What::Request) else { return 0 }; match read(&x, to, n as usize) { Ok(k) => { *did = k as u32; 1 } Err(f) => no(f, 0) } }
    fn InternetReadFileExW(h: usize, b: usize, f: u32, with: usize) -> i32 { let b = Is(b, "INTERNET_BUFFERSW"); let Some(x) = of(h, What::Request) else { return 0 }; match read(&x, b.word("lpvBuffer"), b.four("dwBufferLength") as usize) { Ok(k) => { b.set_four("dwBufferLength", k as u32); 1 } Err(f) => no(f, 0) } }
    fn InternetReadFileExA(h: usize, b: usize, f: u32, with: usize) -> i32 { InternetReadFileExW(h, b, f, with) }
    fn InternetQueryDataAvailable(h: usize, n: *mut u32, f: u32, with: usize) -> i32 { let Some(x) = of(h, What::Request) else { return 0 }; match x.here(|a, p| a.there(p)) { Ok(k) => { if !n.is_null() { *n = k as u32; } 1 } Err(f) => no(f, 0) } }
    fn InternetCloseHandle(h: usize) -> i32 { if net::close(h, INTERNET_STATUS_HANDLE_CLOSING) { 1 } else { set_error(ERROR_INVALID_HANDLE); 0 } }
    fn InternetSetStatusCallbackW(h: usize, call: Back) -> usize { let Some(x) = net::get(h) else { set_error(ERROR_INVALID_HANDLE); return BAD }; let mut s = x.set.lock().unwrap(); s.wants = u32::MAX; std::mem::replace(&mut s.call, call) }
    fn InternetSetStatusCallbackA(h: usize, call: Back) -> usize { InternetSetStatusCallbackW(h, call) }
    fn InternetSetStatusCallback(h: usize, call: Back) -> usize { InternetSetStatusCallbackW(h, call) }
    fn InternetSetOptionW(h: usize, what: u32, at: usize, n: u32) -> i32 { set(h, what, at, n, true) }
    fn InternetSetOptionA(h: usize, what: u32, at: usize, n: u32) -> i32 { set(h, what, at, n, false) }
    fn InternetQueryOptionW(h: usize, what: u32, to: usize, n: *mut u32) -> i32 { asked(h, what, to, n, true) }
    fn InternetQueryOptionA(h: usize, what: u32, to: usize, n: *mut u32) -> i32 { asked(h, what, to, n, false) }
    fn InternetGetLastResponseInfoW(e: *mut u32, to: usize, n: *mut u32) -> i32 { *e = 0; letters("", true, to, n) }
    fn InternetGetLastResponseInfoA(e: *mut u32, to: usize, n: *mut u32) -> i32 { *e = 0; letters("", false, to, n) }

    fn InternetCrackUrlW(t: usize, n: u32, f: u32, to: usize) -> i32 { net::cracked(&text_w(t, if n == 0 { u32::MAX } else { n }), t, true, to, SCHEMES, "URL_COMPONENTSW") }
    fn InternetCrackUrlA(t: usize, n: u32, f: u32, to: usize) -> i32 { net::cracked(&text_a(t, if n == 0 { u32::MAX } else { n }), t, false, to, SCHEMES, "URL_COMPONENTSW") }
    fn InternetCreateUrlW(from: usize, f: u32, to: usize, n: *mut u32) -> i32 { match net::joined(from, true, SCHEMES, "URL_COMPONENTSW") { Some(t) => letters(&t, true, to, n), None => { set_error(ERROR_INVALID_PARAMETER); 0 } } }
    fn InternetCreateUrlA(from: usize, f: u32, to: usize, n: *mut u32) -> i32 { match net::joined(from, false, SCHEMES, "URL_COMPONENTSW") { Some(t) => letters(&t, false, to, n), None => { set_error(ERROR_INVALID_PARAMETER); 0 } } }
    fn InternetCombineUrlW(a: *const u16, b: *const u16, to: usize, n: *mut u32, f: u32) -> i32 { match combined(&wide(a), &wide(b), f) { Some(t) => letters(&t, true, to, n), None => { set_error(ERROR_WINHTTP_INVALID_URL); 0 } } }
    fn InternetCombineUrlA(a: *const u8, b: *const u8, to: usize, n: *mut u32, f: u32) -> i32 { match combined(&narrow(a), &narrow(b), f) { Some(t) => letters(&t, false, to, n), None => { set_error(ERROR_WINHTTP_INVALID_URL); 0 } } }
    fn InternetCanonicalizeUrlW(a: *const u16, to: usize, n: *mut u32, f: u32) -> i32 { match clean(&wide(a), f) { Some(t) => letters(&t, true, to, n), None => { set_error(ERROR_WINHTTP_INVALID_URL); 0 } } }
    fn InternetCanonicalizeUrlA(a: *const u8, to: usize, n: *mut u32, f: u32) -> i32 { match clean(&narrow(a), f) { Some(t) => letters(&t, false, to, n), None => { set_error(ERROR_WINHTTP_INVALID_URL); 0 } } }
    fn InternetTimeFromSystemTimeW(st: *const [u16; 8], rfc: u32, to: *mut u16, n: u32) -> i32 { let t = w(&net::written(st)); if (n as usize) < t.len() * 2 + 2 { set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } put(&t, to, t.len() + 1); 1 }
    fn InternetTimeFromSystemTimeA(st: *const [u16; 8], rfc: u32, to: *mut u8, n: u32) -> i32 { let t = net::written(st); if (n as usize) < t.len() + 1 { set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } put(t.as_bytes(), to, t.len() + 1); 1 }
    fn InternetTimeToSystemTimeW(t: *const u16, to: *mut [u16; 8], x: u32) -> i32 { match http::when(&wide(t)) { Some(t) => { *to = net::moment(t); 1 } None => { set_error(ERROR_INVALID_PARAMETER); 0 } } }
    fn InternetTimeToSystemTimeA(t: *const u8, to: *mut [u16; 8], x: u32) -> i32 { match http::when(&narrow(t)) { Some(t) => { *to = net::moment(t); 1 } None => { set_error(ERROR_INVALID_PARAMETER); 0 } } }

    fn InternetGetConnectedState(f: *mut u32, x: u32) -> i32 { connected(f) }
    fn InternetGetConnectedStateExW(f: *mut u32, name: *mut u16, n: u32, x: u32) -> i32 { if !name.is_null() && n > 0 { put(&w("LAN"), name, n as usize); } connected(f) }
    fn InternetGetConnectedStateExA(f: *mut u32, name: *mut u8, n: u32, x: u32) -> i32 { if !name.is_null() && n > 0 { put(b"LAN", name, n as usize); } connected(f) }
    fn InternetAttemptConnect(x: u32) -> u32 { if connected(std::ptr::null_mut()) != 0 { 0 } else { ERROR_INTERNET_DISCONNECTED } }
    fn InternetCheckConnectionW(url: *const u16, f: u32, x: u32) -> i32 { check(wide(url)) }
    fn InternetCheckConnectionA(url: *const u8, f: u32, x: u32) -> i32 { check(narrow(url)) }
    // (nothing is kept of what was asked for before, so there's nothing to take away)
    fn DeleteUrlCacheEntryW(url: *const u16) -> i32 { let p = kept_at(&wide(url)); if std::fs::remove_file(p).is_ok() { 1 } else { set_error(ERROR_FILE_NOT_FOUND); 0 } }
    fn DeleteUrlCacheEntryA(url: *const u8) -> i32 { let p = kept_at(&narrow(url)); if std::fs::remove_file(p).is_ok() { 1 } else { set_error(ERROR_FILE_NOT_FOUND); 0 } }
    fn DeleteUrlCacheEntry(url: *const u8) -> i32 { DeleteUrlCacheEntryA(url) }
    fn InternetSetCookieW(url: *const u16, name: *const u16, v: *const u16) -> i32 { cookie(&wide(url), &wide(name), &wide(v)) }
    fn InternetSetCookieA(url: *const u8, name: *const u8, v: *const u8) -> i32 { cookie(&narrow(url), &narrow(name), &narrow(v)) }
    fn InternetGetCookieW(url: *const u16, name: *const u16, to: usize, n: *mut u32) -> i32 { let c = Url::of(&wide(url)).and_then(|u| jar().get(&u, Some(&wide(name)).filter(|n| !n.is_empty()).map(|n| n.as_str()))); match c { Some(c) => letters(&c, true, to, n), None => { set_error(ERROR_NO_MORE_ITEMS); 0 } } }
    fn InternetGetCookieA(url: *const u8, name: *const u8, to: usize, n: *mut u32) -> i32 { let c = Url::of(&narrow(url)).and_then(|u| jar().get(&u, Some(&narrow(name)).filter(|n| !n.is_empty()).map(|n| n.as_str()))); match c { Some(c) => letters(&c, false, to, n), None => { set_error(ERROR_NO_MORE_ITEMS); 0 } } }

    fn URLDownloadToFileW(by: usize, url: *const u16, to: *const u16, x: u32, object: usize) -> i32 { download(&wide(url), &path::real(&wide(to)), object) }
    fn URLDownloadToFileA(by: usize, url: *const u8, to: *const u8, x: u32, object: usize) -> i32 { download(&narrow(url), &path::real(&narrow(to)), object) }
    fn URLDownloadToCacheFileW(by: usize, url: *const u16, to: *mut u16, n: u32, x: u32, object: usize) -> i32 { let p = kept_at(&wide(url)); let r = download(&wide(url), &p, object); let t = w(&path::show(&p)); if r == S_OK && put(&t, to, n as usize) as usize > t.len() { return E_OUTOFMEMORY } r }
    fn URLDownloadToCacheFileA(by: usize, url: *const u8, to: *mut u8, n: u32, x: u32, object: usize) -> i32 { let p = kept_at(&narrow(url)); let r = download(&narrow(url), &p, object); let t = path::show(&p); if r == S_OK && put(t.as_bytes(), to, n as usize) as usize > t.len() { return E_OUTOFMEMORY } r }
    fn ObtainUserAgentString(x: u32, to: *mut u8, n: *mut u32) -> i32 { let had = *n as usize; *n = AGENT.len() as u32 + 1; if had < AGENT.len() + 1 { return E_OUTOFMEMORY } put(AGENT.as_bytes(), to, had); S_OK }
}
unsafe fn begin(h: usize, b: usize, wide_ones: bool) -> i32 {
    let Some(x) = of(h, What::Request) else { return 0 };
    let (mut first, mut total) = (&[][..], 0);
    if b != 0 {
        let b = Is(b, "INTERNET_BUFFERSW");
        let (t, n) = (b.word("lpcszHeader"), b.four("dwHeadersLength"));
        let t = if wide_ones { text_w(t, n) } else { text_a(t, n) };
        if !t.trim().is_empty() { if let Err(f) = x.add(&t, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE) { return no(f, 0) } }
        first = room::slice(b.word("lpvBuffer"), b.four("dwBufferLength") as usize);
        total = b.four("dwBufferTotal");
    }
    x.send(first, Some(total as u64), &sending).map_or_else(|f| no(f, 0), |_| { if wants_later(&x) { x.later(|x| unsafe { over(x, 1, 0) }); set_error(ERROR_IO_PENDING); 0 } else { 1 } })
}
fn cookie(url: &str, name: &str, v: &str) -> i32 { match Url::of(url) { Some(u) => { jar().put(&u, &if name.is_empty() { v.to_string() } else { format!("{name}={v}") }); 1 } None => { set_error(ERROR_WINHTTP_INVALID_URL); 0 } } }
