//! A small HTTP client for your own devices only: this PC and the Hearth network's addresses (10.77.x.y). Anything else is
//! refused before a byte is sent, so what you write in the side panel can't leave your devices, and a key goes in a header
//! from here, never on a command line where other programs could see it.

use serde_json::Value;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Fail {
    /// Nobody answers there.
    Nobody,
    /// It was there, and didn't finish in time.
    Slow,
    Broken,
}
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}
impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

/// This PC or the Hearth network.
pub fn yours(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_loopback() || (a.octets()[0] == 10 && a.octets()[1] == 77),
        IpAddr::V6(a) => a.is_loopback(),
    }
}

pub fn ask(method: &str, at: SocketAddr, path: &str, headers: &[(&str, &str)], body: Option<&[u8]>, reach: Duration, total: Duration) -> Result<Reply, Fail> {
    if !yours(&at.ip()) || headers.iter().any(|(k, v)| k.contains(['\r', '\n']) || v.contains(['\r', '\n'])) || path.contains([' ', '\r', '\n']) {
        return Err(Fail::Broken);
    }
    let end = Instant::now() + total;
    let mut s = TcpStream::connect_timeout(&at, reach).map_err(|_| Fail::Nobody)?;
    let _ = s.set_write_timeout(Some(reach.max(Duration::from_secs(5))));
    let mut h = format!("{method} {path} HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\nAccept: */*\r\n");
    for (k, v) in headers {
        h.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(b) = body {
        h.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", b.len()));
    }
    h.push_str("\r\n");
    s.write_all(h.as_bytes()).and_then(|_| s.write_all(body.unwrap_or_default())).map_err(|_| Fail::Broken)?;
    let mut got = Vec::new();
    let mut buf = [0u8; 16384];
    loop {
        if let Some(r) = whole(&got, false) {
            return Ok(r);
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Fail::Slow);
        }
        let _ = s.set_read_timeout(Some(left));
        match s.read(&mut buf) {
            Ok(0) => return whole(&got, true).ok_or(Fail::Broken),
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Err(Fail::Slow),
            Err(_) => return whole(&got, true).ok_or(Fail::Broken),
        }
        if got.len() > 64 << 20 {
            return Err(Fail::Broken);
        }
    }
}

/// The answer, once all of it is here (`ended`: nothing more comes).
fn whole(got: &[u8], ended: bool) -> Option<Reply> {
    let at = got.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&got[..at]).into_owned();
    let rest = &got[at + 4..];
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    let field = |n: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(n)).map(|(_, v)| v.trim().to_lowercase());
    if field("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
        return unchunk(rest).map(|body| Reply { status, body });
    }
    if let Some(n) = field("content-length").and_then(|v| v.parse::<usize>().ok()) {
        return (rest.len() >= n).then(|| Reply { status, body: rest[..n].to_vec() });
    }
    (ended || status == 204).then(|| Reply { status, body: rest.to_vec() })
}
fn unchunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let e = b.windows(2).position(|w| w == b"\r\n")?;
        let n = usize::from_str_radix(std::str::from_utf8(&b[..e]).ok()?.split(';').next()?.trim(), 16).ok()?;
        b = &b[e + 2..];
        if n == 0 {
            return Some(out);
        }
        let next = n.checked_add(2)?;
        if b.len() < next {
            return None;
        }
        out.extend_from_slice(&b[..n]);
        b = &b[next..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_your_own_devices_are_reached() {
        for (a, ok) in [("127.0.0.1", true), ("10.77.3.4", true), ("::1", true), ("10.78.0.1", false), ("192.168.1.4", false), ("8.8.8.8", false)] {
            assert_eq!(yours(&a.parse().unwrap()), ok, "{a}");
        }
        let r = ask("GET", "8.8.8.8:80".parse().unwrap(), "/", &[], None, Duration::from_secs(1), Duration::from_secs(1));
        assert!(matches!(r, Err(Fail::Broken)));
    }
    #[test]
    fn answers_are_read_whole() {
        let r = whole(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi", false).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (200, &b"hi"[..]));
        assert!(whole(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhi", false).is_none());
        let c = b"HTTP/1.1 409 Busy\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=1\r\nde\r\n0\r\n\r\n";
        let r = whole(c, false).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (409, &b"abcde"[..]));
        assert!(whole(&c[..c.len() - 9], false).is_none());
        assert!(unchunk(b"ffffffffffffffff\r\nx").is_none());
    }
}
