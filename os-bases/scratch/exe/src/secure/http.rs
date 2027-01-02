//! Asking a server for something (HTTP/1.1, over TLS or not), as winhttp, wininet and urlmon need it: lines kept open for the next time, proxies, other
//! places it's sent on to, cookies, and what comes in pieces or packed. Errors are Windows' own numbers, which both .dlls share.
use std::{io::{self, Read, Write}, net::{TcpStream, ToSocketAddrs}, sync::{Arc, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use super::{certs, talk, Rules, Shown, Watch};
use crate::facts::*;

/// What went wrong: the number, and when it's about who answered, what was seen.
#[derive(Clone, Debug)]
pub struct Fault { pub code: u32, pub shown: Option<Shown> }
pub fn fault(code: u32) -> Fault { Fault { code, shown: None } }
pub type Did<T> = Result<T, Fault>;
fn io_fault(e: &io::Error) -> Fault { fault(match e.kind() { io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => ERROR_WINHTTP_TIMEOUT, io::ErrorKind::InvalidData => ERROR_WINHTTP_SECURE_FAILURE, _ => ERROR_WINHTTP_CONNECTION_ERROR }) }

// ---- addresses
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Url { pub scheme: String, pub user: String, pub pass: String, pub host: String, pub port: u16, pub path: String, pub extra: String }
impl Url {
    pub fn of(t: &str) -> Option<Url> {
        let (scheme, r) = t.trim().split_once("://")?;
        let scheme = scheme.to_lowercase();
        if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) { return None }
        let (who, path) = r.split_at(r.find(['/', '?', '#']).unwrap_or(r.len()));
        let (user, at) = match who.rsplit_once('@') { Some((u, a)) => (u, a), None => ("", who) };
        let (user, pass) = user.split_once(':').unwrap_or((user, ""));
        // (an address with : in it stands in brackets)
        let cut = at.rfind(':').filter(|i| !at[*i..].contains(']'));
        let (host, port) = match cut { Some(i) => (&at[..i], if at[i + 1..].is_empty() { None } else { Some(at[i + 1..].parse().ok()?) }), None => (at, None) };
        if host.is_empty() && scheme != "file" || host.contains([' ', '<', '>', '\r', '\n']) { return None }
        let (path, extra) = path.split_at(path.find(['?', '#']).unwrap_or(path.len()));
        let usual = match scheme.as_str() { "https" => 443, "ftp" => 21, _ => 80 };
        Some(Url { port: port.unwrap_or(usual), scheme, user: user.into(), pass: pass.into(), host: host.into(), path: path.into(), extra: extra.into() })
    }
    pub fn secret(&self) -> bool { self.scheme == "https" }
    /// What's asked for: without what only the one who asks needs to know (after #).
    pub fn object(&self) -> String { let e = self.extra.split('#').next().unwrap_or(""); escaped(&format!("{}{e}", if self.path.is_empty() { "/" } else { &self.path })) }
    fn usual(&self) -> bool { self.port == if self.secret() { 443 } else { 80 } }
    pub fn place(&self) -> String { if self.usual() { self.host.clone() } else { format!("{}:{}", self.host, self.port) } }
    pub fn whole(&self) -> String { format!("{}://{}{}{}", self.scheme, self.place(), self.path, self.extra) }
    /// Where "../x", "/x", "?x" or a whole one leads from here.
    pub fn then(&self, to: &str) -> Option<Url> {
        let to = to.trim();
        if to.contains("://") && Url::of(to).is_some() { return Url::of(to) }
        if let Some(r) = to.strip_prefix("//") { return Url::of(&format!("{}://{r}", self.scheme)) }
        let base = Url { user: String::new(), pass: String::new(), path: String::new(), extra: String::new(), ..self.clone() };
        if to.starts_with('#') || to.is_empty() { return Some(Url { path: self.path.clone(), extra: format!("{}{to}", self.extra.split('#').next().unwrap_or("")), ..base }) }
        if to.starts_with('?') { return Some(Url { path: self.path.clone(), extra: to.into(), ..base }) }
        let (p, extra) = to.split_at(to.find(['?', '#']).unwrap_or(to.len()));
        let all = if p.starts_with('/') { p.into() } else { format!("{}/{p}", self.path.rsplit_once('/').map_or("", |x| x.0)) };
        let mut v: Vec<&str> = Vec::new();
        let parts: Vec<&str> = all.split('/').skip(1).collect();
        for (i, x) in parts.iter().enumerate() { let last = i + 1 == parts.len(); match *x { "." => if last { v.push("") }, ".." => { v.pop(); if last { v.push(""); } } x => v.push(x) } }
        Some(Url { path: format!("/{}", v.join("/")), extra: extra.into(), ..base })
    }
}
/// What can't stand in a line as it is, as %XX. What's already written so stays.
pub fn escaped(t: &str) -> String { t.bytes().map(|b| if b <= b' ' || b >= 127 || b"\"<>\\^`{|}".contains(&b) { format!("%{b:02X}") } else { (b as char).to_string() }).collect() }

// ---- what stands before what's sent
pub type Lines = Vec<(String, String)>;
pub fn header<'a>(l: &'a Lines, n: &str) -> Option<&'a str> { l.iter().find(|h| h.0.eq_ignore_ascii_case(n)).map(|h| h.1.as_str()) }
/// "Name: value" on each line. One that could smuggle in another isn't taken.
pub fn lines_of(t: &str) -> Option<Lines> { t.split(['\r', '\n']).filter(|l| !l.trim().is_empty()).map(|l| { let (n, v) = l.split_once(':')?; let n = n.trim(); (!n.is_empty() && !n.contains([' ', '\t'])).then(|| (n.to_string(), v.trim().to_string())) }).collect() }
/// "Sun, 06 Nov 1994 08:49:37 GMT" in seconds since 1970.
pub fn when(t: &str) -> Option<i64> {
    let p: Vec<&str> = t.split([' ', '-', ',', ':']).filter(|x| !x.is_empty()).collect();
    let month = |m: &str| ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| m.to_lowercase().starts_with(x)).map(|m| m as i32);
    if p.len() < 7 { return None }
    let n = |i: usize| p[i].parse::<i32>().ok();
    // (the oldest way has the month before the day, and the year at the end)
    let (d, mo, y, h) = if month(p[1]).is_some() { (n(2)?, month(p[1])?, n(6)?, 3) } else { (n(1)?, month(p[2])?, n(3)?, 4) };
    let mut m: libc::tm = unsafe { std::mem::zeroed() };
    (m.tm_mday, m.tm_mon, m.tm_year, m.tm_hour, m.tm_min, m.tm_sec) = (d, mo, if y < 70 { y + 100 } else if y < 1000 { y } else { y - 1900 }, n(h)?, n(h + 1)?, n(h + 2)?);
    Some(unsafe { libc::timegm(&mut m) })
}

// ---- cookies: kept for as long as the program runs
#[derive(Clone, Debug)]
struct Cookie { name: String, value: String, host: String, only: bool, path: String, secret: bool, until: Option<i64> }
#[derive(Default)]
pub struct Jar(Mutex<Vec<Cookie>>);
fn within(host: &str, of: &str) -> bool { host.eq_ignore_ascii_case(of) || host.len() > of.len() && host.to_lowercase().ends_with(&format!(".{}", of.to_lowercase())) && !host.ends_with(|c: char| c.is_ascii_digit()) }
fn since_1970() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
impl Jar {
    pub fn put(&self, u: &Url, line: &str) {
        let mut p = line.split(';');
        let Some((n, v)) = p.next().and_then(|x| x.split_once('=')) else { return };
        let dir = u.path.rsplit_once('/').map_or("/", |x| if x.0.is_empty() { "/" } else { x.0 });
        let mut c = Cookie { name: n.trim().into(), value: v.trim().into(), host: u.host.clone(), only: true, path: dir.into(), secret: false, until: None };
        for a in p {
            let (k, v) = a.split_once('=').unwrap_or((a, ""));
            let v = v.trim();
            match k.trim().to_lowercase().as_str() {
                // (only for itself or what it belongs to, and never for a whole ".com")
                "domain" => { let d = v.trim_start_matches('.'); if !d.contains('.') && !d.eq_ignore_ascii_case(&u.host) || !within(&u.host, d) { return } c.host = d.into(); c.only = false; }
                "path" => if v.starts_with('/') { c.path = v.into(); },
                "secure" => c.secret = true,
                "max-age" => c.until = v.parse::<i64>().ok().map(|n| since_1970() + n),
                "expires" => if c.until.is_none() { c.until = when(v); },
                _ => {}
            }
        }
        if c.secret && !u.secret() { return }
        let mut j = self.0.lock().unwrap();
        j.retain(|x| !(x.name == c.name && x.host.eq_ignore_ascii_case(&c.host) && x.path == c.path));
        if c.until.is_none_or(|t| t > since_1970()) { j.push(c); }
    }
    pub fn get(&self, u: &Url, name: Option<&str>) -> Option<String> {
        let now = since_1970();
        let path = if u.path.is_empty() { "/" } else { &u.path };
        let j = self.0.lock().unwrap();
        let mut v: Vec<&Cookie> = j.iter().filter(|c| c.until.is_none_or(|t| t > now) && (!c.secret || u.secret()) && (if c.only { u.host.eq_ignore_ascii_case(&c.host) } else { within(&u.host, &c.host) }) && path.starts_with(&c.path) && (c.path.ends_with('/') || path.len() == c.path.len() || path.as_bytes()[c.path.len()] == b'/') && name.is_none_or(|n| n == c.name)).collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
        (!v.is_empty()).then(|| v.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; "))
    }
}

// ---- who's asked instead, to ask for us
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Through { #[default] System, Direct, Named(String, String) }
pub fn system_proxy() -> Option<(String, String)> {
    let env = |n: &str| std::env::var(n).ok().or_else(|| std::env::var(n.to_uppercase()).ok()).filter(|v| !v.trim().is_empty());
    let (h, s) = (env("http_proxy"), env("https_proxy"));
    let all = env("all_proxy");
    let list: Vec<String> = [("http", h.or(all.clone())), ("https", s.or(all))].into_iter().filter_map(|(n, v)| Some(format!("{n}={}", v?.trim_end_matches('/')))).collect();
    (!list.is_empty()).then(|| (list.join(";"), env("no_proxy").unwrap_or_default().replace(',', ";")))
}
impl Through {
    /// The one for this address: (host, port, and "name:password" when it wants one).
    fn to(&self, u: &Url) -> Did<Option<(String, u16, String)>> {
        let (list, not) = match self { Through::Direct => return Ok(None), Through::Named(a, b) => (a.clone(), b.clone()), Through::System => match system_proxy() { Some(x) => x, None => return Ok(None) } };
        let host = u.host.to_lowercase();
        for n in not.split([';', ' ']).filter(|n| !n.is_empty()) { let n = n.to_lowercase(); if n == "*" || n == "<local>" && !host.contains('.') || within(&host, n.trim_start_matches("*.").trim_start_matches('.')) || crate::file::fits(&host, &n) { return Ok(None) } }
        let p = list.split([';', ' ']).filter(|p| !p.is_empty()).find_map(|p| match p.split_once('=') { Some((k, v)) => k.eq_ignore_ascii_case(&u.scheme).then_some(v), None => Some(p) });
        let Some(p) = p else { return Ok(None) };
        let p = if p.contains("://") { p.to_string() } else { format!("http://{p}") };
        // (only the plain kind is here; going past one that was asked for would tell others what it was there to hide)
        let Some(x) = Url::of(&p).filter(|x| x.scheme == "http") else { return Err(fault(ERROR_WINHTTP_CANNOT_CONNECT)) };
        Ok(Some((x.host, x.port, if x.user.is_empty() { String::new() } else { format!("{}:{}", x.user, x.pass) })))
    }
}

// ---- lines
enum Wire { Plain(TcpStream), Secret(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>) }
impl Read for Wire { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { match self { Wire::Plain(s) => s.read(b), Wire::Secret(s) => s.read(b) } } }
impl Write for Wire { fn write(&mut self, b: &[u8]) -> io::Result<usize> { match self { Wire::Plain(s) => s.write(b), Wire::Secret(s) => s.write(b) } } fn flush(&mut self) -> io::Result<()> { match self { Wire::Plain(s) => s.flush(), Wire::Secret(s) => s.flush() } } }
pub struct Line { wire: io::BufReader<Wire>, key: String, pub shown: Option<Shown>, pub strength: u32, proxied: bool, since: Instant, used: bool }
#[derive(Default)]
pub struct Pool(Mutex<Vec<Line>>);
#[derive(Clone)]
pub struct How { pub rules: Rules, pub old: bool, pub new: bool, pub through: Through, pub connect: Duration, pub send: Duration, pub receive: Duration, pub proxy_sign: String }
impl Default for How { fn default() -> How { How { rules: Rules::default(), old: true, new: true, through: Through::System, connect: Duration::from_secs(60), send: Duration::from_secs(30), receive: Duration::from_secs(30), proxy_sign: String::new() } } }
fn some(d: Duration) -> Option<Duration> { (!d.is_zero()).then_some(d) }

/// A way to call it off from outside: the line that's in use just now.
#[derive(Default)]
pub struct Stop(Mutex<(bool, Option<TcpStream>)>);
impl Stop {
    pub fn now(&self) { let mut s = self.0.lock().unwrap(); s.0 = true; if let Some(t) = s.1.take() { let _ = t.shutdown(std::net::Shutdown::Both); } }
    pub fn is(&self) -> bool { self.0.lock().unwrap().0 }
    fn on(&self, t: &TcpStream) -> Did<()> { let mut s = self.0.lock().unwrap(); if s.0 { return Err(fault(ERROR_WINHTTP_OPERATION_CANCELLED)) } s.1 = t.try_clone().ok(); Ok(()) }
}

fn dial(host: &str, port: u16, how: &How) -> Did<TcpStream> {
    let all: Vec<_> = (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|_| fault(ERROR_WINHTTP_NAME_NOT_RESOLVED))?.collect();
    let mut last = fault(ERROR_WINHTTP_CANNOT_CONNECT);
    for a in all {
        match if let Some(t) = some(how.connect) { TcpStream::connect_timeout(&a, t) } else { TcpStream::connect(a) } {
            Ok(s) => { let _ = s.set_nodelay(true); let _ = s.set_read_timeout(some(how.receive)); let _ = s.set_write_timeout(some(how.send)); return Ok(s) }
            Err(e) => last = fault(if e.kind() == io::ErrorKind::TimedOut { ERROR_WINHTTP_TIMEOUT } else { ERROR_WINHTTP_CANNOT_CONNECT }),
        }
    }
    Err(last)
}
fn sign(who: &str) -> String { format!("Basic {}", super::trust::base64(who.as_bytes())) }
/// What's wrong with who answered, as the one number for it.
pub fn refused(s: &Shown, rules: &Rules) -> u32 {
    let other = s.other_name && rules.name;
    match certs::worst(s.wrong & !rules.overlook, other) { CERT_E_UNTRUSTEDROOT | CERT_E_CHAINING => ERROR_WINHTTP_SECURE_INVALID_CA, CERT_E_CN_NO_MATCH => ERROR_WINHTTP_SECURE_CERT_CN_INVALID, CERT_E_EXPIRED => ERROR_WINHTTP_SECURE_CERT_DATE_INVALID, CRYPT_E_REVOKED => ERROR_WINHTTP_SECURE_CERT_REVOKED, CRYPT_E_REVOCATION_OFFLINE => ERROR_WINHTTP_SECURE_CERT_REV_FAILED, CERT_E_WRONG_USAGE => ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE, _ => ERROR_WINHTTP_SECURE_INVALID_CERT }
}
fn line_to(u: &Url, how: &How, pool: &Pool, stop: &Stop, fresh: bool) -> Did<Line> {
    let via = how.through.to(u)?;
    // (only a line that was opened by the very same rules is the same line)
    let key = format!("{}|{}|{}|{via:?}|{:x}|{}|{:?}|{}|{}{}|{}", u.scheme, u.host.to_lowercase(), u.port, how.rules.overlook, how.rules.name, how.rules.revoked, how.rules.by_itself, how.old, how.new, how.proxy_sign);
    if !fresh {
        let mut p = pool.0.lock().unwrap();
        p.retain(|l| l.since.elapsed() < Duration::from_secs(55));
        if let Some(i) = p.iter().rposition(|l| l.key == key) {
            let mut l = p.swap_remove(i);
            drop(p);
            let t = match l.wire.get_ref() { Wire::Plain(s) => s, Wire::Secret(s) => &s.sock };
            let _ = t.set_read_timeout(some(how.receive));
            let _ = t.set_write_timeout(some(how.send));
            stop.on(t)?;
            l.used = true;
            return Ok(l)
        }
    }
    let mut s = match &via { Some((h, p, _)) => dial(h, *p, how)?, None => dial(&u.host, u.port, how)? };
    stop.on(&s)?;
    let (mut shown, mut strength) = (None, 0);
    let wire = if u.secret() {
        if let Some((_, _, who)) = &via {
            let who = if who.is_empty() { how.proxy_sign.clone() } else { who.clone() };
            let at = format!("{}:{}", u.host, u.port);
            s.write_all(format!("CONNECT {at} HTTP/1.1\r\nHost: {at}\r\n{}\r\n", if who.is_empty() { String::new() } else { format!("Proxy-Authorization: {}\r\n", sign(&who)) }).as_bytes()).map_err(|e| io_fault(&e))?;
            // (letter by letter: what comes after the empty line is no longer the proxy's)
            let mut b = Vec::new();
            let mut one = [0u8; 1];
            while !b.ends_with(b"\r\n\r\n") { if b.len() > 65536 { return Err(fault(ERROR_WINHTTP_INVALID_SERVER_RESPONSE)) } s.read_exact(&mut one).map_err(|e| io_fault(&e))?; b.push(one[0]); }
            if !String::from_utf8_lossy(&b).split(' ').nth(1).is_some_and(|c| c.starts_with('2')) { return Err(fault(ERROR_WINHTTP_CANNOT_CONNECT)) }
        }
        let (mut t, watch): (_, Arc<Watch>) = talk(&u.host, how.rules.clone(), vec![b"http/1.1".to_vec()], how.old, how.new).map_err(|_| fault(ERROR_WINHTTP_SECURE_CHANNEL_ERROR))?;
        while t.is_handshaking() {
            if let Err(e) = t.complete_io(&mut s) {
                let bad = watch.shown.lock().unwrap().clone().filter(|x| !how.rules.by_itself && (x.wrong & !how.rules.overlook != 0 || x.other_name && how.rules.name));
                if let Some(x) = bad { return Err(Fault { code: refused(&x, &how.rules), shown: Some(x) }) }
                return Err(if e.kind() == io::ErrorKind::InvalidData { fault(ERROR_WINHTTP_SECURE_CHANNEL_ERROR) } else { io_fault(&e) })
            }
        }
        shown = watch.shown.lock().unwrap().clone();
        strength = t.negotiated_cipher_suite().map_or(0, |c| if format!("{:?}", c.suite()).contains("AES_128") { 128 } else { 256 });
        Wire::Secret(Box::new(rustls::StreamOwned::new(t, s)))
    } else { Wire::Plain(s) };
    Ok(Line { wire: io::BufReader::with_capacity(16384, wire), key, shown, strength, proxied: via.is_some() && !u.secret(), since: Instant::now(), used: false })
}

// ---- one thing that's asked for
#[derive(Clone)]
pub struct Ask { pub url: Url, pub verb: String, pub version: String, pub lines: Lines, pub how: How, pub sign: Option<String>, pub cookies: bool, pub unpack: bool, pub keep: bool, pub object: Option<String> }
enum Left { None, Some(u64), Pieces(u64, bool), ToTheEnd }
enum Packed { Gzip(Box<flate2::write::MultiGzDecoder<Vec<u8>>>), Zlib(Box<flate2::write::ZlibDecoder<Vec<u8>>>), Raw(Box<flate2::write::DeflateDecoder<Vec<u8>>>), Unknown }
pub struct Answer { pub url: Url, pub status: u32, pub text: String, pub version: String, pub lines: Lines, pub shown: Option<Shown>, pub strength: u32, line: Option<Line>, left: Left, packed: Option<Packed>, ready: Vec<u8>, at: usize, keep: bool }

/// The line, and the head already sent: what's to be given along comes next.
pub struct Sent { ask: Ask, line: Line, pub given: Vec<u8>, whole: bool, pub asked: Lines }
pub fn head(a: &Ask, length: Option<u64>, jar: &Jar, l: &Line) -> (String, Lines) {
    let u = &a.url;
    let mut h: Lines = Vec::new();
    if header(&a.lines, "host").is_none() { h.push(("Host".into(), u.place())); }
    h.extend(a.lines.iter().cloned());
    if let Some(s) = &a.sign { if header(&h, "authorization").is_none() { h.push(("Authorization".into(), sign(s))); } }
    if l.proxied { let who = a.how.through.to(u).ok().flatten().map(|p| p.2).filter(|w| !w.is_empty()).unwrap_or_else(|| a.how.proxy_sign.clone()); if !who.is_empty() { h.push(("Proxy-Authorization".into(), sign(&who))); } }
    if a.cookies { if let Some(c) = jar.get(u, None) { match h.iter_mut().find(|x| x.0.eq_ignore_ascii_case("cookie")) { Some(x) => { x.1 = format!("{}; {c}", x.1); } None => h.push(("Cookie".into(), c)) } } }
    if a.unpack && header(&h, "accept-encoding").is_none() { h.push(("Accept-Encoding".into(), "gzip, deflate".into())); }
    if let Some(n) = length { if header(&h, "content-length").is_none() && header(&h, "transfer-encoding").is_none() { h.push(("Content-Length".into(), n.to_string())); } }
    if header(&h, "connection").is_none() { h.push(("Connection".into(), if a.keep { "Keep-Alive" } else { "close" }.into())); }
    let object = a.object.clone().unwrap_or_else(|| u.object());
    let what = if l.proxied { format!("http://{}{object}", u.place()) } else { object };
    (format!("{} {what} {}\r\n{}\r\n", a.verb, a.version, h.iter().map(|x| format!("{}: {}\r\n", x.0, x.1)).collect::<String>()), h)
}
const KEPT: usize = 64 << 20;
pub fn send(a: Ask, body: &[u8], total: Option<u64>, pool: &Pool, jar: &Jar, stop: &Stop, met: &mut dyn FnMut(&Line) -> Did<()>) -> Did<Sent> {
    let length = total.or(if body.is_empty() && !matches!(a.verb.as_str(), "POST" | "PUT" | "PATCH") { None } else { Some(body.len() as u64) });
    let mut fresh = false;
    loop {
        let mut line = line_to(&a.url, &a.how, pool, stop, fresh)?;
        met(&line)?;
        let (h, asked) = head(&a, length, jar, &line);
        // (head and body together when they're small: one trip less)
        let mut b = h.into_bytes();
        let together = body.len() < 32768;
        if together { b.extend(body); }
        let w = line.wire.get_mut();
        let r = w.write_all(&b).and_then(|_| if together { Ok(()) } else { w.write_all(body) }).and_then(|_| w.flush());
        match r {
            Ok(()) => return Ok(Sent { whole: body.len() <= KEPT, given: if body.len() <= KEPT { body.into() } else { Vec::new() }, ask: a, line, asked }),
            // (one that lay there may have been closed from the other side meanwhile)
            Err(_) if line.used && !stop.is() => fresh = true,
            Err(e) => return Err(if stop.is() { fault(ERROR_WINHTTP_OPERATION_CANCELLED) } else { io_fault(&e) }),
        }
    }
}
impl Sent {
    pub fn more(&mut self, b: &[u8]) -> Did<()> {
        self.line.wire.get_mut().write_all(b).map_err(|e| io_fault(&e))?;
        if self.whole && self.given.len() + b.len() <= KEPT { self.given.extend(b); } else { self.whole = false; self.given = Vec::new(); }
        Ok(())
    }
}
fn text_line(l: &mut Line, most: usize) -> io::Result<String> {
    let mut b = Vec::new();
    loop {
        let mut one = [0u8; 1];
        if l.wire.read(&mut one)? == 0 { return Err(if b.is_empty() { io::ErrorKind::UnexpectedEof.into() } else { io::Error::other("cut off") }) }
        if one[0] == b'\n' { break }
        b.push(one[0]);
        if b.len() > most { return Err(io::Error::other("too long")) }
    }
    if b.last() == Some(&b'\r') { b.pop(); }
    Ok(match String::from_utf8(b) { Ok(t) => t, Err(e) => e.into_bytes().iter().map(|b| *b as char).collect() })
}
/// Where it's sent on to, and what it's called then: everything a program may want to hear about before it happens.
pub struct Policy { pub most: u32, pub to_plain: bool, pub follow: bool }
pub fn answer(mut s: Sent, p: &Policy, pool: &Pool, jar: &Jar, stop: &Stop, met: &mut dyn FnMut(&Line) -> Did<()>, moved: &mut dyn FnMut(&str)) -> Did<(Answer, Lines)> {
    let (mut hops, mut signed, mut again) = (0, s.ask.sign.is_some(), false);
    loop {
        let mut a = match one_answer(&mut s, jar) {
            Ok(a) => a,
            Err(_) if stop.is() => return Err(fault(ERROR_WINHTTP_OPERATION_CANCELLED)),
            // (the server had closed the old line before we asked: nothing was lost, so once more on a new one)
            Err((true, _)) if s.line.used && s.whole && !again => { again = true; let given = std::mem::take(&mut s.given); let n = given.len() as u64; pool.0.lock().unwrap().retain(|l| l.key != s.line.key); let had_length = header(&s.asked, "content-length").is_some(); s = send(s.ask.clone(), &given, had_length.then_some(n), pool, jar, stop, met)?; continue }
            Err((_, e)) => return Err(e),
        };
        let ask = s.ask;
        a.line = Some(s.line);
        // (its name and password are only said when they're asked for)
        if a.status == 401 && !signed && !ask.url.user.is_empty() && a.lines.iter().any(|h| h.0.eq_ignore_ascii_case("www-authenticate") && h.1.to_lowercase().starts_with("basic")) && s.whole {
            signed = true;
            a.drain(pool);
            let mut next = ask;
            next.sign = Some(format!("{}:{}", next.url.user, next.url.pass));
            s = send(next, &s.given, None, pool, jar, stop, met)?;
            continue
        }
        let to = header(&a.lines, "location").filter(|_| matches!(a.status, 301 | 302 | 303 | 307 | 308) && p.follow);
        let Some(to) = to.and_then(|t| ask.url.then(t)).filter(|u| matches!(u.scheme.as_str(), "http" | "https") && (p.to_plain || u.secret() || !ask.url.secret())) else { return Ok((a, s.asked)) };
        hops += 1;
        if hops > p.most { return Err(fault(ERROR_WINHTTP_REDIRECT_FAILED)) }
        if matches!(a.status, 307 | 308) && !s.whole { return Ok((a, s.asked)) }
        moved(&to.whole());
        a.drain(pool);
        let mut next = ask;
        // (what was meant for one site isn't told to another)
        if !next.url.host.eq_ignore_ascii_case(&to.host) || next.url.port != to.port || next.url.scheme != to.scheme { next.sign = None; next.lines.retain(|h| !["authorization", "cookie", "host"].iter().any(|n| h.0.eq_ignore_ascii_case(n))); signed = true; }
        let (user, pass) = (std::mem::take(&mut next.url.user), std::mem::take(&mut next.url.pass));
        next.url = Url { user: if signed { String::new() } else { user }, pass: if signed { String::new() } else { pass }, ..to };
        next.object = None;
        let bare = a.status == 303 && next.verb != "HEAD" || matches!(a.status, 301 | 302) && next.verb == "POST";
        if bare { next.verb = "GET".into(); next.lines.retain(|h| !h.0.to_lowercase().starts_with("content-") && !h.0.eq_ignore_ascii_case("transfer-encoding")); }
        s = send(next, if bare { &[] } else { &s.given }, None, pool, jar, stop, met)?;
    }
}
/// (`true`: nothing at all came)
fn one_answer(s: &mut Sent, jar: &Jar) -> Result<Answer, (bool, Fault)> {
    let l = &mut s.line;
    let odd = || (false, fault(ERROR_WINHTTP_INVALID_SERVER_RESPONSE));
    if let Err(e) = l.wire.get_mut().flush() { return Err((true, io_fault(&e))) }
    let (mut first, mut lines, mut status);
    loop {
        first = text_line(l, 65536).map_err(|e| (matches!(e.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe), io_fault(&e)))?;
        if first.is_empty() { continue }
        let mut p = first.splitn(3, ' ');
        if !p.next().is_some_and(|v| v.starts_with("HTTP/")) { return Err(odd()) }
        status = p.next().and_then(|n| n.trim().parse::<u32>().ok()).ok_or_else(odd)?;
        lines = Lines::new();
        let mut all = 0;
        loop {
            let t = text_line(l, 65536).map_err(|e| (false, io_fault(&e)))?;
            if t.is_empty() { break }
            all += t.len();
            if all > 1 << 20 { return Err((false, fault(ERROR_WINHTTP_HEADER_SIZE_OVERFLOW))) }
            // (one that goes on in the next line, as it was done long ago)
            if t.starts_with([' ', '\t']) { if let Some(x) = lines.last_mut() { x.1 = format!("{} {}", x.1, t.trim()); } continue }
            let (n, v) = t.split_once(':').ok_or_else(odd)?;
            lines.push((n.trim().into(), v.trim().into()));
        }
        // (100: go on, the real one comes later)
        if !(100..200).contains(&status) || status == 101 { break }
    }
    if s.ask.cookies { for h in lines.iter().filter(|h| h.0.eq_ignore_ascii_case("set-cookie")) { jar.put(&s.ask.url, &h.1); } }
    let mut p = first.splitn(3, ' ');
    let version = p.next().unwrap_or("").to_string();
    let text = p.nth(1).unwrap_or("").to_string();
    let has = |n: &str, v: &str| lines.iter().any(|h| h.0.eq_ignore_ascii_case(n) && h.1.to_lowercase().split(',').any(|x| x.trim() == v));
    let pieces = has("transfer-encoding", "chunked");
    let left = if s.ask.verb == "HEAD" || status == 204 || status == 304 || status == 101 { Left::None } else if pieces { Left::Pieces(0, false) } else if let Some(n) = header(&lines, "content-length") { let n = n.split(',').next().unwrap_or("").trim().parse::<u64>().map_err(|_| odd())?; if n == 0 { Left::None } else { Left::Some(n) } } else { Left::ToTheEnd };
    let keep = s.ask.keep && !has("connection", "close") && (version != "HTTP/1.0" || has("connection", "keep-alive")) && !matches!(left, Left::ToTheEnd) && status != 101;
    let packed = if !s.ask.unpack || matches!(left, Left::None) { None } else if has("content-encoding", "gzip") || has("content-encoding", "x-gzip") { Some(Packed::Gzip(Box::new(flate2::write::MultiGzDecoder::new(Vec::new())))) } else if has("content-encoding", "deflate") { Some(Packed::Unknown) } else { None };
    // (once it's unpacked, what was said about the packed one isn't true any more)
    if packed.is_some() { lines.retain(|h| !h.0.eq_ignore_ascii_case("content-length") && !h.0.eq_ignore_ascii_case("content-encoding")); }
    Ok(Answer { url: s.ask.url.clone(), status, text, version, lines, shown: l.shown.clone(), strength: l.strength, line: None, left, packed, ready: Vec::new(), at: 0, keep })
}
impl Answer {
    /// The next part as it comes over the line: 0 is the end of it.
    fn raw(&mut self, b: &mut [u8]) -> Did<usize> {
        let cut = || fault(ERROR_WINHTTP_CONNECTION_ERROR);
        let Some(l) = self.line.as_mut() else { return Ok(0) };
        match &mut self.left {
            Left::None => Ok(0),
            // (one that ends by closing: a secret line has to say that it's the end, or somebody may have cut it)
            Left::ToTheEnd => { let n = l.wire.read(b).map_err(|e| io_fault(&e))?; if n == 0 { self.left = Left::None; } Ok(n) }
            Left::Some(n) => { let most = b.len().min(*n as usize); let k = l.wire.read(&mut b[..most]).map_err(|e| io_fault(&e))?; if k == 0 && most > 0 { return Err(cut()) } *n -= k as u64; if *n == 0 { self.left = Left::None; } Ok(k) }
            Left::Pieces(n, begun) => {
                if *n == 0 {
                    if *begun { text_line(l, 16).map_err(|_| cut())?; }
                    let t = text_line(l, 8192).map_err(|e| io_fault(&e))?;
                    *n = u64::from_str_radix(t.split(';').next().unwrap_or("").trim(), 16).map_err(|_| fault(ERROR_WINHTTP_INVALID_SERVER_RESPONSE))?;
                    *begun = true;
                    if *n == 0 { while !text_line(l, 65536).map_err(|_| cut())?.is_empty() {} self.left = Left::None; return Ok(0) }
                }
                let most = b.len().min(*n as usize);
                let k = l.wire.read(&mut b[..most]).map_err(|e| io_fault(&e))?;
                if k == 0 && most > 0 { return Err(cut()) }
                *n -= k as u64;
                Ok(k)
            }
        }
    }
    fn fill(&mut self) -> Did<()> {
        while self.at >= self.ready.len() {
            self.ready.clear();
            self.at = 0;
            let mut b = vec![0u8; 32768];
            let n = self.raw(&mut b)?;
            let bad = |_: io::Error| fault(ERROR_WINHTTP_INVALID_SERVER_RESPONSE);
            if n == 0 {
                match self.packed.take() { Some(Packed::Gzip(g)) => self.ready = g.finish().map_err(bad)?, Some(Packed::Zlib(z)) => self.ready = z.finish().map_err(bad)?, Some(Packed::Raw(z)) => self.ready = z.finish().map_err(bad)?, _ => {} }
                return Ok(())
            }
            b.truncate(n);
            // ("deflate" is said for two things: with a head or without)
            if let Some(Packed::Unknown) = self.packed { self.packed = Some(if b[0] & 15 == 8 { Packed::Zlib(Box::new(flate2::write::ZlibDecoder::new(Vec::new()))) } else { Packed::Raw(Box::new(flate2::write::DeflateDecoder::new(Vec::new()))) }); }
            self.ready = match &mut self.packed { None | Some(Packed::Unknown) => b, Some(Packed::Gzip(g)) => { g.write_all(&b).map_err(bad)?; std::mem::take(g.get_mut()) } Some(Packed::Zlib(z)) => { z.write_all(&b).map_err(bad)?; std::mem::take(z.get_mut()) } Some(Packed::Raw(z)) => { z.write_all(&b).map_err(bad)?; std::mem::take(z.get_mut()) } };
        }
        Ok(())
    }
    /// How much can be read at once. Waits until there's something: 0 is the end.
    pub fn there(&mut self, pool: &Pool) -> Did<usize> { self.fill()?; let n = self.ready.len() - self.at; if n == 0 { self.done(pool); } Ok(n) }
    pub fn read(&mut self, b: &mut [u8], pool: &Pool) -> Did<usize> { if b.is_empty() { return Ok(0) } let n = self.there(pool)?.min(b.len()); b[..n].copy_from_slice(&self.ready[self.at..self.at + n]); self.at += n; Ok(n) }
    /// The whole line is read: somebody else may have it.
    fn done(&mut self, pool: &Pool) { if let Some(mut l) = self.line.take() { if self.keep && matches!(self.left, Left::None) { l.since = Instant::now(); let mut p = pool.0.lock().unwrap(); if p.len() < 32 { p.push(l); } } } }
    fn drain(&mut self, pool: &Pool) { let mut b = [0u8; 8192]; let mut all = 0; while let Ok(n) = self.raw(&mut b) { all += n; if n == 0 { self.done(pool); return } if all > 1 << 20 { break } } self.line = None; }
}

/// A plain download for our own use (the lists of certificates taken back: they're signed, so how they come doesn't matter).
pub fn plain_get(url: &str, most: usize) -> Option<Vec<u8>> {
    let u = Url::of(url)?;
    let t = Duration::from_secs(10);
    let how = How { connect: t, send: t, receive: t, ..How::default() };
    let (pool, jar, stop) = (Pool::default(), Jar::default(), Stop::default());
    let a = Ask { url: u, verb: "GET".into(), version: "HTTP/1.1".into(), lines: vec![("User-Agent".into(), "Microsoft-CryptoAPI/10.0".into())], how, sign: None, cookies: false, unpack: false, keep: false, object: None };
    let s = send(a, &[], None, &pool, &jar, &stop, &mut |_| Ok(())).ok()?;
    let (mut a, _) = answer(s, &Policy { most: 5, to_plain: true, follow: true }, &pool, &jar, &stop, &mut |_| Ok(()), &mut |_| {}).ok()?;
    if a.status != 200 { return None }
    let (mut v, mut b) = (Vec::new(), vec![0u8; 65536]);
    loop { let n = a.read(&mut b, &pool).ok()?; if n == 0 { return Some(v) } v.extend(&b[..n]); if v.len() > most { return None } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn u(t: &str) -> Url { Url::of(t).unwrap() }
    #[test]
    fn addresses() {
        let x = u("HTTPS://me:pw@Example.com:8443/a/b.txt?q=1#z");
        assert_eq!((x.scheme.as_str(), x.user.as_str(), x.pass.as_str(), x.host.as_str(), x.port, x.path.as_str(), x.extra.as_str()), ("https", "me", "pw", "Example.com", 8443, "/a/b.txt", "?q=1#z"));
        assert_eq!((x.object().as_str(), u("http://[::1]:81").host.as_str(), u("http://[::1]").port, u("http://a").object().as_str()), ("/a/b.txt?q=1", "[::1]", 80, "/"));
        assert!(Url::of("a/b").is_none() && Url::of("http://").is_none() && Url::of("http://a b/").is_none() && Url::of("http://a:x/").is_none());
        for (to, whole) in [("c", "https://Example.com:8443/a/c"), ("/c?d", "https://Example.com:8443/c?d"), ("../../c/./d/", "https://Example.com:8443/c/d/"), ("//b.c/d", "https://b.c/d"), ("http://z/", "http://z/"), ("?r", "https://Example.com:8443/a/b.txt?r")] { assert_eq!(x.then(to).unwrap().whole(), whole, "{to}"); }
        assert_eq!(escaped("/a b%20ü\""), "/a%20b%20%C3%BC%22");
    }
    #[test]
    fn dates_and_lines() {
        for t in ["Sun, 06 Nov 1994 08:49:37 GMT", "Sunday, 06-Nov-94 08:49:37 GMT", "Sun Nov  6 08:49:37 1994"] { assert_eq!(when(t), Some(784_111_777), "{t}"); }
        assert!(when("soon").is_none() && lines_of("A: b\r\nC:d\r\n").unwrap() == [("A".to_string(), "b".to_string()), ("C".into(), "d".into())] && lines_of("no").is_none() && lines_of("a b: c").is_none());
    }
    #[test]
    fn cookies_go_where_they_belong() {
        let j = Jar::default();
        let s = u("https://www.site.org/a/b");
        for c in ["one=1", "two=2; Domain=.site.org; Path=/", "no=3; Domain=org", "no=4; Domain=other.org", "s=5; Secure; Path=/", "gone=6; Max-Age=0"] { j.put(&s, c); }
        assert_eq!(j.get(&s, None).unwrap(), "one=1; two=2; s=5");
        assert_eq!(j.get(&u("http://x.site.org/"), None).unwrap(), "two=2");
        assert!(j.get(&u("http://site.org.evil.com/"), None).is_none() && j.get(&u("https://www.site.org/ab"), Some("one")).is_none());
    }
    #[test]
    fn who_is_asked_instead() {
        let t = Through::Named("http=p:81;https=http://a:b@q:82".into(), "*.near.org;<local>".into());
        assert_eq!(t.to(&u("http://x.org/")).unwrap(), Some(("p".into(), 81, String::new())));
        assert_eq!(t.to(&u("https://x.org/")).unwrap(), Some(("q".into(), 82, "a:b".into())));
        assert!(t.to(&u("http://a.near.org/")).unwrap().is_none() && t.to(&u("http://here/")).unwrap().is_none() && Through::Named("socks5://s:1".into(), String::new()).to(&u("http://x.org/")).is_err());
    }
}
