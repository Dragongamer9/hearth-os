//! What winhttp and wininet have in common: a session, a server in it, and something asked of that server, each with a handle and what was set for it.
use std::{collections::HashMap, sync::{atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst}, Arc, Mutex}, time::{Duration, SystemTime, UNIX_EPOCH}};

use super::{http::{self, fault, Answer, Ask, Did, Fault, How, Jar, Lines, Policy, Pool, Sent, Stop, Through, Url}, room, trust::Revoked};
use crate::{facts::*, k32, run, win::*};

/// What can be set for each: a new one begins with what the one above it has.
#[derive(Clone)]
pub struct Set { pub how: How, pub agent: String, pub follow: bool, pub to_plain: bool, pub most: u32, pub cookies: bool, pub keep: bool, pub unpack: bool, pub overlook: u32, pub with: usize, pub call: usize, pub wants: u32, pub user: String, pub pass: String, pub later: bool }
impl Default for Set { fn default() -> Set { Set { how: How::default(), agent: String::new(), follow: true, to_plain: false, most: 10, cookies: true, keep: true, unpack: false, overlook: 0, with: 0, call: 0, wants: 0, user: String::new(), pass: String::new(), later: false } } }
#[derive(Default)]
pub struct Shared { pub pool: Pool, pub jar: Arc<Jar> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Session, Server, Request }
pub enum Going { Nothing, Asked(Box<Sent>), Here(Box<Answer>), Over }
pub struct Hand { pub h: usize, pub what: What, pub up: Option<Arc<Hand>>, pub shared: Arc<Shared>, pub set: Mutex<Set>, pub place: Mutex<(String, u16)>, pub ask: Mutex<(String, String, bool, String)>, pub lines: Mutex<Lines>, pub asked: Mutex<Lines>, pub going: Mutex<Going>, pub stop: Arc<Stop>, pub shown: Mutex<(Option<super::Shown>, u32)>, pub busy: AtomicU32, pub at: Mutex<Option<Url>>, told_gone: AtomicU32 }
static ALL: Mutex<Option<HashMap<usize, Arc<Hand>>>> = Mutex::new(None);

pub fn new(what: What, up: Option<Arc<Hand>>, set: Set) -> Arc<Hand> { let s = up.as_ref().map_or_else(Default::default, |u| u.shared.clone()); made(what, up, set, s) }
/// With cookies that others have, too.
pub fn top(what: What, set: Set, jar: Arc<Jar>) -> Arc<Hand> { made(what, None, set, Arc::new(Shared { pool: Pool::default(), jar })) }
fn made(what: What, up: Option<Arc<Hand>>, set: Set, shared: Arc<Shared>) -> Arc<Hand> {
    static NEXT: AtomicUsize = AtomicUsize::new(0x00CC_0004);
    let h = NEXT.fetch_add(4, SeqCst);
    let x = Arc::new(Hand { h, what, up, shared, set: Mutex::new(set), place: Mutex::default(), ask: Mutex::default(), lines: Mutex::default(), asked: Mutex::default(), going: Mutex::new(Going::Nothing), stop: Arc::default(), shown: Mutex::default(), busy: AtomicU32::new(0), at: Mutex::default(), told_gone: AtomicU32::new(0) });
    ALL.lock().unwrap().get_or_insert_with(HashMap::new).insert(h, x.clone());
    x
}
pub fn get(h: usize) -> Option<Arc<Hand>> { ALL.lock().unwrap().as_ref().and_then(|a| a.get(&h).cloned()) }
/// Calls off what's still going on, and says for the last time that it's gone once nothing of it is left.
pub fn close(h: usize, gone: u32) -> bool {
    let Some(x) = ALL.lock().unwrap().as_mut().and_then(|a| a.remove(&h)) else { return false };
    x.stop.now();
    x.told_gone.store(gone, SeqCst);
    // (somebody who's at work on it says it when they're done)
    if x.busy.load(SeqCst) == 0 { x.say_gone(); }
    true
}

impl Hand {
    /// Tells the program what's going on, when it wants to hear it.
    pub unsafe fn say(&self, what: u32, with: usize, n: u32) {
        let (call, wants, own) = { let s = self.set.lock().unwrap(); (s.call, s.wants, s.with) };
        if call == 0 || wants & what == 0 && wants != u32::MAX { return }
        run::at_home();
        let f: extern "win64" fn(usize, usize, u32, usize, u32) = std::mem::transmute(call);
        f(self.h, own, what, with, n);
    }
    fn say_gone(&self) { let what = self.told_gone.swap(0, SeqCst); if what != 0 { let h = self.h; unsafe { self.say(what, &raw const h as usize, room::word() as u32) } } }
    /// In a thread of our own, for a program that doesn't wait. What it ends with is said by `f` itself.
    pub fn later(self: &Arc<Hand>, f: impl FnOnce(&Arc<Hand>) + Send + 'static) {
        let me = self.clone();
        me.busy.fetch_add(1, SeqCst);
        std::thread::spawn(move || { unsafe { run::at_home(); } f(&me); if me.busy.fetch_sub(1, SeqCst) == 1 { me.say_gone(); } });
    }
    pub fn url(&self) -> Url {
        if let Some(u) = &*self.at.lock().unwrap() { return u.clone() }
        let place = self.up.as_ref().map_or_else(Default::default, |u| u.place.lock().unwrap().clone());
        let a = self.ask.lock().unwrap();
        let s = self.set.lock().unwrap();
        let (path, extra) = a.1.split_at(a.1.find(['?', '#']).unwrap_or(a.1.len()));
        Url { scheme: if a.2 { "https" } else { "http" }.into(), user: s.user.clone(), pass: s.pass.clone(), host: place.0, port: place.1, path: path.into(), extra: extra.into() }
    }
    /// Everything that's known by now, ready to be sent.
    fn whole(&self) -> Ask {
        let url = { *self.at.lock().unwrap() = None; self.url() };
        let (verb, object, _, version) = self.ask.lock().unwrap().clone();
        let s = self.set.lock().unwrap();
        let mut lines = self.lines.lock().unwrap().clone();
        if http::header(&lines, "user-agent").is_none() && !s.agent.is_empty() { lines.insert(0, ("User-Agent".into(), s.agent.clone())); }
        let mut how = s.how.clone();
        how.rules.overlook |= super::certs_overlooked(s.overlook);
        how.rules.name &= s.overlook & SECURITY_FLAG_IGNORE_CERT_CN_INVALID == 0;
        Ask { url, verb, version, lines, how, sign: None, cookies: s.cookies, unpack: s.unpack, keep: s.keep, object: Some(http::escaped(object.split('#').next().unwrap_or(""))).filter(|o| o.starts_with('/') || o == "*") }
    }
    fn met<'a>(&'a self, tell: &'a dyn Fn(&Hand)) -> impl FnMut(&http::Line) -> Did<()> + 'a { move |l| { *self.shown.lock().unwrap() = (l.shown.clone(), l.strength); tell(self); if self.stop.is() { Err(fault(ERROR_WINHTTP_OPERATION_CANCELLED)) } else { Ok(()) } } }
    /// `total`: how much will come altogether, when it isn't all here yet.
    pub fn send(&self, body: &[u8], total: Option<u64>, tell: &dyn Fn(&Hand)) -> Did<()> {
        let a = self.whole();
        let mut g = self.going.lock().unwrap();
        // (asked once more with the same handle: what's left of the last answer is read first, so that the line can go on)
        if let Going::Here(mut a) = std::mem::replace(&mut *g, Going::Nothing) { let mut b = vec![0u8; 65536]; let mut all = 0; while let Ok(n) = a.read(&mut b, &self.shared.pool) { all += n; if n == 0 || all > 1 << 20 { break } } }
        let s = http::send(a, body, total, &self.shared.pool, &self.shared.jar, &self.stop, &mut self.met(tell)).map_err(|f| self.keep(f))?;
        *self.asked.lock().unwrap() = s.asked.clone();
        *g = Going::Asked(Box::new(s));
        Ok(())
    }
    fn keep(&self, f: Fault) -> Fault { if let Some(s) = &f.shown { *self.shown.lock().unwrap() = (Some(s.clone()), 0); } f }
    pub fn give(&self, b: &[u8]) -> Did<()> { match &mut *self.going.lock().unwrap() { Going::Asked(s) => s.more(b), _ => Err(fault(ERROR_WINHTTP_INCORRECT_HANDLE_STATE)) } }
    pub fn receive(&self, tell: &dyn Fn(&Hand), moved: &dyn Fn(&Hand, &str)) -> Did<()> {
        let mut g = self.going.lock().unwrap();
        let s = match std::mem::replace(&mut *g, Going::Over) { Going::Asked(s) => s, Going::Here(a) => { *g = Going::Here(a); return Ok(()) } x => { *g = x; return Err(fault(ERROR_WINHTTP_INCORRECT_HANDLE_STATE)) } };
        let p = { let s = self.set.lock().unwrap(); Policy { most: s.most, to_plain: s.to_plain, follow: s.follow } };
        let (a, asked) = http::answer(*s, &p, &self.shared.pool, &self.shared.jar, &self.stop, &mut self.met(tell), &mut |to| moved(self, to)).map_err(|f| self.keep(f))?;
        *self.asked.lock().unwrap() = asked;
        *self.at.lock().unwrap() = Some(a.url.clone());
        *g = Going::Here(Box::new(a));
        Ok(())
    }
    pub fn here<T>(&self, f: impl FnOnce(&mut Answer, &Pool) -> Did<T>) -> Did<T> { match &mut *self.going.lock().unwrap() { Going::Here(a) => f(a, &self.shared.pool).map_err(|e| if self.stop.is() { fault(ERROR_WINHTTP_OPERATION_CANCELLED) } else { e }), _ => Err(fault(ERROR_WINHTTP_INCORRECT_HANDLE_STATE)) } }

    /// Adds "Name: value" lines, or puts them in place of those that are there.
    pub fn add(&self, t: &str, how: u32) -> Did<()> {
        let Some(new) = http::lines_of(t) else { return Err(fault(ERROR_INVALID_PARAMETER)) };
        let mut l = self.lines.lock().unwrap();
        for (n, v) in new {
            let at = l.iter().position(|h| h.0.eq_ignore_ascii_case(&n));
            let has = |b: u32| how & b != 0;
            match at {
                Some(_) if has(WINHTTP_ADDREQ_FLAG_ADD_IF_NEW) => return Err(fault(ERROR_WINHTTP_HEADER_ALREADY_EXISTS)),
                Some(i) if has(WINHTTP_ADDREQ_FLAG_REPLACE) => { l.retain({ let mut k = 0; move |h| { k += 1; k - 1 == i || !h.0.eq_ignore_ascii_case(&n) } }); if v.is_empty() { l.remove(i); } else { l[i].1 = v; } }
                Some(i) if has(WINHTTP_ADDREQ_FLAG_COALESCE_WITH_COMMA) => l[i].1 = format!("{}, {v}", l[i].1),
                Some(i) if has(WINHTTP_ADDREQ_FLAG_COALESCE_WITH_SEMICOLON) => l[i].1 = format!("{}; {v}", l[i].1),
                None if has(WINHTTP_ADDREQ_FLAG_REPLACE) && !has(WINHTTP_ADDREQ_FLAG_ADD) => return Err(fault(ERROR_WINHTTP_HEADER_NOT_FOUND)),
                _ => l.push((n, v)),
            }
        }
        Ok(())
    }
}

// ---- what a server said, by the numbers both .dlls have for it
pub enum Told { Text(String), Number(u32), Time([u16; 8]) }
const NUMBERED: &[(u32, &str)] = &[(WINHTTP_QUERY_MIME_VERSION, "MIME-Version"), (WINHTTP_QUERY_CONTENT_TYPE, "Content-Type"), (WINHTTP_QUERY_CONTENT_TRANSFER_ENCODING, "Content-Transfer-Encoding"), (WINHTTP_QUERY_CONTENT_ID, "Content-ID"), (WINHTTP_QUERY_CONTENT_DESCRIPTION, "Content-Description"), (WINHTTP_QUERY_CONTENT_LENGTH, "Content-Length"), (WINHTTP_QUERY_CONTENT_LANGUAGE, "Content-Language"), (WINHTTP_QUERY_ALLOW, "Allow"), (WINHTTP_QUERY_DATE, "Date"), (WINHTTP_QUERY_EXPIRES, "Expires"), (WINHTTP_QUERY_LAST_MODIFIED, "Last-Modified"), (WINHTTP_QUERY_PRAGMA, "Pragma"), (WINHTTP_QUERY_CONNECTION, "Connection"), (WINHTTP_QUERY_ACCEPT, "Accept"), (WINHTTP_QUERY_ACCEPT_ENCODING, "Accept-Encoding"), (WINHTTP_QUERY_ACCEPT_LANGUAGE, "Accept-Language"), (WINHTTP_QUERY_AUTHORIZATION, "Authorization"), (WINHTTP_QUERY_CONTENT_ENCODING, "Content-Encoding"), (WINHTTP_QUERY_LOCATION, "Location"), (WINHTTP_QUERY_REFERER, "Referer"), (WINHTTP_QUERY_RETRY_AFTER, "Retry-After"), (WINHTTP_QUERY_SERVER, "Server"), (WINHTTP_QUERY_USER_AGENT, "User-Agent"), (WINHTTP_QUERY_WWW_AUTHENTICATE, "WWW-Authenticate"), (WINHTTP_QUERY_PROXY_AUTHENTICATE, "Proxy-Authenticate"), (WINHTTP_QUERY_ACCEPT_RANGES, "Accept-Ranges"), (WINHTTP_QUERY_SET_COOKIE, "Set-Cookie"), (WINHTTP_QUERY_COOKIE, "Cookie"), (WINHTTP_QUERY_AGE, "Age"), (WINHTTP_QUERY_CACHE_CONTROL, "Cache-Control"), (WINHTTP_QUERY_CONTENT_LOCATION, "Content-Location"), (WINHTTP_QUERY_CONTENT_MD5, "Content-MD5"), (WINHTTP_QUERY_CONTENT_RANGE, "Content-Range"), (WINHTTP_QUERY_ETAG, "ETag"), (WINHTTP_QUERY_HOST, "Host"), (WINHTTP_QUERY_RANGE, "Range"), (WINHTTP_QUERY_TRANSFER_ENCODING, "Transfer-Encoding"), (WINHTTP_QUERY_UPGRADE, "Upgrade"), (WINHTTP_QUERY_VARY, "Vary"), (WINHTTP_QUERY_VIA, "Via"), (WINHTTP_QUERY_WARNING, "Warning"), (WINHTTP_QUERY_CONTENT_DISPOSITION, "Content-Disposition")];
pub fn moment(t: i64) -> [u16; 8] { unsafe { let mut m: libc::tm = std::mem::zeroed(); libc::gmtime_r(&t, &mut m); [m.tm_year as u16 + 1900, m.tm_mon as u16 + 1, m.tm_wday as u16, m.tm_mday as u16, m.tm_hour as u16, m.tm_min as u16, m.tm_sec as u16, 0] } }
/// `index`: which one of several, and the next one's number afterwards.
pub fn told(x: &Hand, level: u32, name: &str, index: &mut u32) -> Did<Told> {
    let what = level & 0xffff;
    let ours = level & WINHTTP_QUERY_FLAG_REQUEST_HEADERS != 0;
    let none = || fault(ERROR_WINHTTP_HEADER_NOT_FOUND);
    let (lines, first, status, text, version) = if ours { let l = x.asked.lock().unwrap().clone(); let l = if l.is_empty() { x.lines.lock().unwrap().clone() } else { l }; let a = x.ask.lock().unwrap(); (l, format!("{} {} {}", a.0, a.1, a.3), 0, String::new(), a.3.clone()) } else { x.here(|a, _| Ok((a.lines.clone(), format!("{} {} {}", a.version, a.status, a.text), a.status, a.text.clone(), a.version.clone())))? };
    let one = |n: &str, index: &mut u32| { let v = lines.iter().filter(|h| h.0.eq_ignore_ascii_case(n)).nth(*index as usize).map(|h| h.1.clone()).ok_or_else(none)?; *index += 1; Ok::<String, Fault>(v) };
    let t = match what {
        WINHTTP_QUERY_STATUS_CODE if !ours => status.to_string(),
        WINHTTP_QUERY_STATUS_TEXT if !ours => text,
        WINHTTP_QUERY_VERSION => version,
        WINHTTP_QUERY_REQUEST_METHOD => x.ask.lock().unwrap().0.clone(),
        WINHTTP_QUERY_RAW_HEADERS_CRLF => format!("{first}\r\n{}\r\n", lines.iter().map(|h| format!("{}: {}\r\n", h.0, h.1)).collect::<String>()),
        WINHTTP_QUERY_RAW_HEADERS => format!("{first}\0{}", lines.iter().map(|h| format!("{}: {}\0", h.0, h.1)).collect::<String>()),
        WINHTTP_QUERY_CUSTOM => one(name, index)?,
        _ => one(NUMBERED.iter().find(|n| n.0 == what).ok_or_else(|| fault(ERROR_WINHTTP_INVALID_QUERY_REQUEST))?.1, index)?,
    };
    if level & WINHTTP_QUERY_FLAG_NUMBER != 0 { return t.trim().parse().map(Told::Number).map_err(|_| none()) }
    if level & WINHTTP_QUERY_FLAG_SYSTEMTIME != 0 { return http::when(&t).map(|t| Told::Time(moment(t))).ok_or_else(none) }
    Ok(Told::Text(t))
}
/// Into the program's room, counted in bytes: with its end when it doesn't fit, without when it does.
pub unsafe fn into_room(t: &str, wide_ones: bool, to: usize, n: *mut u32) -> i32 {
    let b: Vec<u8> = if wide_ones { w(t).into_iter().chain([0]).flat_map(u16::to_le_bytes).collect() } else { t.bytes().chain([0]).collect() };
    let end = if wide_ones { 2 } else { 1 };
    if to == 0 || (*n as usize) < b.len() { *n = b.len() as u32; set_error(ERROR_INSUFFICIENT_BUFFER); return 0 }
    std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, b.len());
    *n = (b.len() - end) as u32;
    1
}
pub unsafe fn told_into(t: Told, wide_ones: bool, to: usize, n: *mut u32) -> i32 {
    match t {
        Told::Text(t) => into_room(&t, wide_ones, to, n),
        Told::Number(v) => fixed(&v.to_le_bytes(), to, n),
        Told::Time(t) => fixed(&t.map(u16::to_le_bytes).concat(), to, n),
    }
}
pub unsafe fn fixed(b: &[u8], to: usize, n: *mut u32) -> i32 { let had = *n as usize; *n = b.len() as u32; if to == 0 || had < b.len() { set_error(ERROR_INSUFFICIENT_BUFFER); return 0 } std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, b.len()); 1 }
pub fn no<T>(f: Fault, v: T) -> T { set_error(f.code); v }
pub fn ms(n: u32) -> Duration { if n == u32::MAX { Duration::ZERO } else { Duration::from_millis(n as u64) } }
pub fn ms_of(d: Duration) -> u32 { if d.is_zero() { u32::MAX } else { d.as_millis() as u32 } }
pub fn revoke(s: &mut Set) { s.how.rules.revoked = Revoked::All; }

// ---- an address in its parts: each is a place for a text, or a 0 with a length that isn't, to be shown where in the address it is
pub unsafe fn cracked(t: &str, at: usize, wide_ones: bool, to: usize, schemes: [u32; 3], what: &'static str) -> i32 {
    let bad = |e: u32| { set_error(e); 0 };
    let Some(u) = Url::of(t) else { return bad(if t.contains(':') { ERROR_WINHTTP_INVALID_URL } else { ERROR_WINHTTP_UNRECOGNIZED_SCHEME }) };
    let scheme = match u.scheme.as_str() { "http" => schemes[0], "https" => schemes[1], "ftp" if schemes[2] != 0 => schemes[2], _ => return bad(ERROR_WINHTTP_UNRECOGNIZED_SCHEME) };
    let c = room::Is(to, what);
    let size = if wide_ones { 2 } else { 1 };
    // (where each one begins, counted from the start)
    let t = t.trim_start();
    let s = t.find("://").unwrap_or(0);
    let low = |x: usize| if wide_ones { t[..x].encode_utf16().count() } else { x };
    let who = s + 3;
    let host = who + t[who..].split(['/', '?', '#']).next().unwrap_or("").rfind('@').map_or(0, |i| i + 1);
    let path = who + t[who..].find(['/', '?', '#']).unwrap_or(t.len() - who);
    let parts = [("Scheme", "lpszScheme", "dwSchemeLength", 0, &t[..s]), ("HostName", "lpszHostName", "dwHostNameLength", host, u.host.as_str()), ("UserName", "lpszUserName", "dwUserNameLength", who, u.user.as_str()), ("Password", "lpszPassword", "dwPasswordLength", who + u.user.len() + 1, u.pass.as_str()), ("UrlPath", "lpszUrlPath", "dwUrlPathLength", path, u.path.as_str()), ("ExtraInfo", "lpszExtraInfo", "dwExtraInfoLength", path + u.path.len(), u.extra.as_str())];
    // (who has no place for what comes after ? gets it along with the path)
    let no_extra = c.word("lpszExtraInfo") == 0 && c.four("dwExtraInfoLength") == 0;
    let both = format!("{}{}", u.path, u.extra);
    for (n, p, l, begins, v) in parts {
        let v = if n == "UrlPath" && no_extra { both.as_str() } else { v };
        let (place, room) = (c.word(p), c.four(l));
        let b: Vec<u8> = if wide_ones { w(v).into_iter().flat_map(u16::to_le_bytes).collect() } else { v.into() };
        let len = b.len() / size;
        if place != 0 {
            if (room as usize) < len + 1 { c.set_four(l, len as u32 + 1); return bad(ERROR_INSUFFICIENT_BUFFER) }
            std::ptr::copy_nonoverlapping(b.as_ptr(), place as *mut u8, b.len());
            std::ptr::write_bytes((place + b.len()) as *mut u8, 0, size);
            c.set_four(l, len as u32);
        } else if room != 0 { c.set_word(p, if len == 0 && n != "UrlPath" && n != "ExtraInfo" { 0 } else { at + low(begins.min(t.len())) * size }); c.set_four(l, len as u32); }
    }
    c.set_four("nScheme", scheme);
    c.set_two("nPort", u.port);
    1
}
pub unsafe fn joined(from: usize, wide_ones: bool, schemes: [u32; 3], what: &'static str) -> Option<String> {
    let c = room::Is(from, what);
    let text = |p: &str, l: &str| { let (at, n) = (c.word(p), c.four(l)); let n = if n == 0 { u32::MAX } else { n }; if wide_ones { room::text_w(at, n) } else { room::text_a(at, n) } };
    let scheme = match c.four("nScheme") { s if s == schemes[0] => "http".into(), s if s == schemes[1] => "https".into(), s if s == schemes[2] && s != 0 => "ftp".into(), _ => text("lpszScheme", "dwSchemeLength") };
    let (host, user, pass) = (text("lpszHostName", "dwHostNameLength"), text("lpszUserName", "dwUserNameLength"), text("lpszPassword", "dwPasswordLength"));
    if host.is_empty() || scheme.is_empty() { return None }
    let port = c.two("nPort");
    let usual = match scheme.as_str() { "https" => 443, "ftp" => 21, _ => 80 };
    let path = text("lpszUrlPath", "dwUrlPathLength");
    Some(format!("{scheme}://{}{}{host}{}{}{path}{}", user, if user.is_empty() { String::new() } else if pass.is_empty() { "@".into() } else { format!(":{pass}@") }, if port != 0 && port != usual { format!(":{port}") } else { String::new() }, if path.is_empty() || path.starts_with('/') { "" } else { "/" }, text("lpszExtraInfo", "dwExtraInfoLength")))
}
/// A moment as servers write it.
pub unsafe fn written(st: *const [u16; 8]) -> String { let t = (*st).map(|x| x as usize); format!("{}, {:02} {} {} {:02}:{:02}:{:02} GMT", ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t[2] % 7], t[3], ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(t[1].max(1) - 1) % 12], t[0], t[4], t[5], t[6]) }
pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// Memory the program gives back with GlobalFree.
pub unsafe fn handed(t: &str) -> usize { if t.is_empty() { return 0 } let v = w(t); let p = k32::LocalAlloc(0, v.len() * 2 + 2) as usize; put(&v, p as *mut u16, v.len() + 1); p }
pub fn through(kind: u32, list: String, not: String, named: u32, direct: u32) -> Through { if kind == direct { Through::Direct } else if kind == named && !list.is_empty() { Through::Named(list, not) } else { Through::System } }
