//! One question to a service on this PC (127.0.0.1 only), answered as JSON.

use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// None when nobody answers in time, it says no, or it isn't JSON. (HTTP/1.0: the answer ends when they close.)
pub fn get_json(port: u16, path: &str, secs: f64) -> Option<Value> {
    let wait = Duration::from_secs_f64(secs);
    let end = Instant::now() + wait;
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), wait).ok()?;
    s.set_write_timeout(Some(wait)).ok()?;
    s.write_all(format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let (mut got, mut b) = (Vec::new(), [0u8; 16384]);
    let body_at = |g: &[u8]| g.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4);
    loop {
        // Some servers keep the line open even so: the length they gave says when it's all here.
        if let Some(i) = body_at(&got) {
            let head = String::from_utf8_lossy(&got[..i]).to_lowercase();
            let len = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok());
            if len.is_some_and(|n| got.len() - i >= n) { break; }
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || got.len() > 4 << 20 { return None; }
        s.set_read_timeout(Some(left)).ok()?;
        match s.read(&mut b) { Ok(0) => break, Ok(n) => got.extend_from_slice(&b[..n]), Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => return None }
    }
    let code = String::from_utf8_lossy(got.get(..12)?).split(' ').nth(1)?.parse::<u16>().ok()?;
    if !(200..300).contains(&code) { return None; }
    serde_json::from_slice(&got[body_at(&got)?..]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_refusals_and_silence() {
        for (say, want) in [("HTTP/1.0 200 OK\r\n\r\n{\"a\": 1}", Some(serde_json::json!({"a": 1}))), ("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]", Some(serde_json::json!([]))),
                            ("HTTP/1.0 500 No\r\n\r\n{}", None), ("HTTP/1.0 200 OK\r\n\r\nnot json", None), ("", None), ("x", None)] {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            let t = std::thread::spawn(move || { let (mut c, _) = l.accept().unwrap(); let mut b = [0; 1024]; let _ = c.read(&mut b); let _ = c.write_all(say.as_bytes()); });
            assert_eq!(get_json(port, "/x", 2.0), want, "{say}");
            t.join().unwrap();
        }
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let t = Instant::now();
        assert_eq!(get_json(l.local_addr().unwrap().port(), "/x", 0.3), None);
        assert!(t.elapsed() < Duration::from_secs(3));
    }
}
