//! Printers and scanners on a USB cable that need no driver: most since about 2013 speak the network's own language over the cable too
//! ("IPP over USB"). `usb-printers` gives each one a door on this PC only (127.0.0.1, the same number every time, so the printer keeps
//! working after it's been unplugged), and CUPS and scanimage use it like one on the network. udev starts it when such a printer is
//! plugged in (60-hearth-programs.rules) and it ends when the last one is gone.

use crate::{read, R};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const NOW: &str = "/run/hearth/usb-printers.json";
const PORTS: &str = "/var/lib/hearth/system/usb-printer-ports.json";

#[derive(Debug)]
pub struct Plugged {
    pub name: String,
    pub port: u16,
}

pub fn plugged_in() -> Vec<Plugged> {
    let v: Value = serde_json::from_str(&read(NOW)).unwrap_or(Value::Null);
    v.as_array().into_iter().flatten().filter_map(|p| Some(Plugged { name: p["name"].as_str()?.into(), port: p["port"].as_u64()? as u16 })).collect()
}

/// The two ends of the cable.
pub trait Line {
    fn send(&mut self, b: &[u8]) -> Result<(), String>;
    /// What came, nothing when there's nothing yet; Err when it was unplugged or took too long.
    fn receive(&mut self) -> Result<Vec<u8>, String>;
    /// After a talk that broke off in the middle: both ends start over.
    fn start_over(&mut self) {}
}

struct Usb {
    i: nusb::Interface,
    out: u8,
    back: u8,
    alt: u8,
    last: Instant,
}
/// Waits for the cable, but not for ever.
fn wait<T>(what: impl std::future::Future<Output = nusb::transfer::Completion<T>>) -> Result<T, String> {
    futures_lite::future::block_on(futures_lite::future::or(async { what.await.into_result().map_err(|e| e.to_string()) }, async {
        async_io::Timer::after(Duration::from_secs(300)).await;
        Err("the printer took too long".into())
    }))
}
impl Line for Usb {
    fn send(&mut self, b: &[u8]) -> Result<(), String> {
        for c in b.chunks(16384) {
            wait(self.i.bulk_out(self.out, c.to_vec()))?;
        }
        self.last = Instant::now();
        Ok(())
    }
    fn receive(&mut self) -> Result<Vec<u8>, String> {
        let b = wait(self.i.bulk_in(self.back, nusb::transfer::RequestBuffer::new(16384)))?;
        if !b.is_empty() {
            self.last = Instant::now();
        } else if self.last.elapsed() > Duration::from_secs(300) {
            return Err("the printer took too long".into());
        } else {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(b)
    }
    fn start_over(&mut self) {
        let _ = self.i.set_alt_setting(self.alt);
    }
}

/// How a message's body ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Body {
    None,
    Length(u64),
    Chunks,
    Close,
}

fn field<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
}

fn body(head: &str, answer_to: Option<&str>) -> Body {
    if let Some(method) = answer_to {
        let code: u32 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
        if method == "HEAD" || code / 100 == 1 || code == 204 || code == 304 {
            return Body::None;
        }
    }
    if field(head, "transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        return Body::Chunks;
    }
    match field(head, "content-length").and_then(|v| v.parse().ok()) {
        Some(0) => Body::None,
        Some(n) => Body::Length(n),
        None if answer_to.is_some() => Body::Close,
        None => Body::None,
    }
}

/// Follows a chunked body and says where it ends.
#[derive(Default)]
struct Chunks {
    left: u64,
    line: Vec<u8>,
    /// 0: a size line, 1: the bytes and their line end, 2: what's after the last chunk
    at: u8,
}
impl Chunks {
    /// How many of these bytes belong to it, and whether it's over.
    fn take(&mut self, b: &[u8]) -> Result<(usize, bool), String> {
        let mut i = 0;
        while i < b.len() {
            if self.at == 1 {
                let n = self.left.min((b.len() - i) as u64);
                self.left -= n;
                i += n as usize;
                if self.left == 0 {
                    self.at = 0;
                }
                continue;
            }
            self.line.push(b[i]);
            i += 1;
            if self.line.len() > 8192 {
                return Err("a line without an end".into());
            }
            if !self.line.ends_with(b"\n") {
                continue;
            }
            let l = String::from_utf8_lossy(&std::mem::take(&mut self.line)).trim().to_string();
            if self.at == 2 {
                if l.is_empty() {
                    return Ok((i, true));
                }
                continue;
            }
            let n = u64::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16).map_err(|_| "a chunk without a size")?;
            (self.at, self.left) = if n == 0 { (2, 0) } else { (1, n.checked_add(2).ok_or("a chunk without a size")?) };
        }
        Ok((i, false))
    }
}

/// Hands one message on: its head, then its body as far as it goes. `have`: what's read already; what's left over stays in it.
fn pass(have: &mut Vec<u8>, answer_to: Option<&str>, more: &mut dyn FnMut() -> Result<Vec<u8>, String>, give: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<String, String> {
    let end = loop {
        if let Some(i) = have.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if have.len() > 65536 {
            return Err("a head without an end".into());
        }
        have.extend(more()?);
    };
    let head = String::from_utf8_lossy(&have[..end]).to_string();
    let kind = body(&head, answer_to);
    give(&have[..end])?;
    have.drain(..end);
    let mut left = if let Body::Length(n) = kind { n } else { 0 };
    let mut chunks = Chunks::default();
    loop {
        let (n, over) = match kind {
            Body::None => (0, true),
            Body::Length(_) => {
                let n = left.min(have.len() as u64);
                left -= n;
                (n as usize, left == 0)
            }
            Body::Chunks => chunks.take(have)?,
            Body::Close => (have.len(), false),
        };
        if n > 0 {
            give(&have[..n])?;
            have.drain(..n);
        }
        if over {
            return Ok(head);
        }
        match more() {
            Ok(b) => have.extend(b),
            // (one that ends by stopping: that's its end)
            Err(_) if kind == Body::Close => return Ok(head),
            Err(e) => return Err(e),
        }
    }
}

/// One program talking to the printer: a question and its answer at a time, until it hangs up. An answer is always taken from the cable
/// to its end, also when the program has gone.
pub fn talk(mut tcp: TcpStream, line: &mut dyn Line) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(120)));
    let _ = tcp.set_nodelay(true);
    let (mut asked, mut said) = (Vec::new(), Vec::new());
    loop {
        // Nothing goes to the printer before there's something to say.
        if asked.is_empty() {
            let mut b = [0u8; 16384];
            let n = tcp.read(&mut b).map_err(e)?;
            if n == 0 {
                return Ok(());
            }
            asked.extend(&b[..n]);
        }
        let mut from = tcp.try_clone().map_err(e)?;
        let mut to = tcp.try_clone().map_err(e)?;
        let mut begun = false;
        let q = pass(&mut asked, None, &mut || {
            let mut b = vec![0u8; 16384];
            let n = from.read(&mut b).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("it hung up".into());
            }
            b.truncate(n);
            Ok(b)
        }, &mut |b| {
            if !begun {
                begun = true;
                // "May I send the rest?" is answered here: the cable has no such pause.
                let h = String::from_utf8_lossy(b);
                if field(&h, "expect").is_some_and(|v| v.eq_ignore_ascii_case("100-continue")) {
                    to.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").map_err(|e| e.to_string())?;
                    let without: String = h.split_inclusive("\r\n").filter(|l| !l.to_ascii_lowercase().starts_with("expect:")).collect();
                    return line.send(without.as_bytes());
                }
            }
            line.send(b)
        })?;
        let method = q.split_whitespace().next().unwrap_or("GET").to_string();
        let mut gone = false;
        loop {
            let a = pass(&mut said, Some(&method), &mut || line.receive(), &mut |b| {
                if !gone && tcp.write_all(b).is_err() {
                    gone = true;
                }
                Ok(())
            })?;
            // (a "go on" that comes anyway isn't the answer yet)
            if !a.split_whitespace().nth(1).is_some_and(|c| c.starts_with('1')) {
                break;
            }
        }
        if gone || field(&q, "connection").is_some_and(|c| c.eq_ignore_ascii_case("close")) {
            return Ok(());
        }
    }
}

/// Lines nobody uses right now.
struct Free<T>(Mutex<Vec<T>>, Condvar);

fn door(l: TcpListener, free: Arc<Free<Usb>>, gone: Arc<std::sync::atomic::AtomicBool>) {
    for s in l.incoming().flatten() {
        let (free, gone) = (free.clone(), gone.clone());
        std::thread::spawn(move || {
            let mut line = {
                let mut v = free.0.lock().unwrap();
                loop {
                    match v.pop() {
                        Some(l) => break l,
                        None => v = free.1.wait(v).unwrap(),
                    }
                }
            };
            line.last = Instant::now();
            if let Err(e) = talk(s, &mut line) {
                line.start_over();
                if e.contains("disconnect") {
                    gone.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            free.0.lock().unwrap().push(line);
            free.1.notify_one();
        });
    }
}

/// The number of a printer's door: the one it had, or the next free one.
fn port_for(kept: &mut Map<String, Value>, who: &str) -> u16 {
    if let Some(p) = kept.get(who).and_then(Value::as_u64) {
        return p as u16;
    }
    let p = (60000u16..60100).find(|p| !kept.values().any(|v| v.as_u64() == Some(*p as u64))).unwrap_or(60099);
    kept.insert(who.into(), json!(p));
    p
}

fn save(path: &str, v: &Value) -> Result<(), String> {
    let e = |e: std::io::Error| format!("{path}: {e}");
    if let Some(d) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(d).map_err(e)?;
    }
    let tmp = format!("{path}.new");
    std::fs::write(&tmp, v.to_string()).map_err(e)?;
    std::fs::rename(&tmp, path).map_err(e)
}

fn open(d: &nusb::DeviceInfo) -> Result<Vec<Usb>, String> {
    let dev = d.open().map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    let places: Vec<(u8, u8, u8, u8)> = dev.active_configuration().map_err(|e| e.to_string())?.interface_alt_settings().filter(|a| (a.class(), a.subclass(), a.protocol()) == (7, 1, 4)).filter_map(|a| {
        let bulk = |i: bool| a.endpoints().find(|e| e.transfer_type() == nusb::transfer::EndpointType::Bulk && (e.address() & 0x80 != 0) == i).map(|e| e.address());
        Some((a.interface_number(), a.alternate_setting(), bulk(false)?, bulk(true)?))
    }).collect();
    for (n, alt, out, back) in places {
        // (the kernel's own printer driver may hold it)
        let i = dev.detach_and_claim_interface(n).map_err(|e| e.to_string())?;
        if alt != 0 {
            i.set_alt_setting(alt).map_err(|e| e.to_string())?;
        }
        lines.push(Usb { i, out, back, alt, last: Instant::now() });
    }
    if lines.is_empty() { Err("it has no such line".into()) } else { Ok(lines) }
}

pub fn serve() -> R {
    let mut open_now: Vec<(nusb::DeviceId, Value, Arc<std::sync::atomic::AtomicBool>)> = Vec::new();
    let mut empty = 0;
    // Ones that couldn't be opened: tried again a few times, said once.
    let mut failed: Vec<(nusb::DeviceId, u32)> = Vec::new();
    loop {
        let there: Vec<nusb::DeviceInfo> = nusb::list_devices().map_err(|e| e.to_string())?.collect();
        let before = open_now.len();
        open_now.retain(|(id, _, gone)| there.iter().any(|d| d.id() == *id) && !gone.load(std::sync::atomic::Ordering::Relaxed));
        let mut changed = before != open_now.len();
        for d in &there {
            // Which interfaces it has at first; the one for this is often another setting of the same.
            if open_now.iter().any(|o| o.0 == d.id()) || !d.interfaces().any(|i| i.class() == 7) || failed.iter().any(|f| f.0 == d.id() && f.1 > 3) {
                continue;
            }
            let name = [d.manufacturer_string().unwrap_or(""), d.product_string().unwrap_or("Printer")].join(" ").trim().to_string();
            match open(d) {
                Ok(lines) => {
                    // A list that can't be read isn't replaced: doors for now only.
                    let text = read(PORTS);
                    let kept = if text.is_empty() { Some(Map::new()) } else { serde_json::from_str::<Value>(&text).ok().and_then(|v| v.as_object().cloned()) };
                    let known = kept.is_some();
                    let mut kept = kept.unwrap_or_default();
                    let n = kept.len();
                    let port = port_for(&mut kept, &format!("{:04x}:{:04x}:{}", d.vendor_id(), d.product_id(), d.serial_number().unwrap_or("")));
                    if known && kept.len() != n {
                        if let Err(e) = save(PORTS, &Value::Object(kept)) {
                            eprintln!("{e}");
                        }
                    }
                    match TcpListener::bind(("127.0.0.1", port)) {
                        Ok(l) => {
                            println!("{name}: ready on this PC's door {port} ({} lines)", lines.len());
                            let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
                            let (free, g) = (Arc::new(Free(Mutex::new(lines), Condvar::new())), gone.clone());
                            std::thread::spawn(move || door(l, free, g));
                            open_now.push((d.id(), json!({"name": name, "maker": d.manufacturer_string().unwrap_or(""), "model": d.product_string().unwrap_or("Printer"), "port": port}), gone));
                            changed = true;
                        }
                        // (it was unplugged and is back: its door from before is still open in this program; started again it's right)
                        Err(e) => {
                            save(NOW, &json!([]))?;
                            return Err(format!("{name}: its door {port} can't be opened: {e}").into());
                        }
                    }
                }
                Err(e) => match failed.iter_mut().find(|f| f.0 == d.id()) {
                    Some(f) => f.1 += 1,
                    None => {
                        eprintln!("{name}: {e}");
                        failed.push((d.id(), 1));
                    }
                },
            }
        }
        if changed {
            save(NOW, &Value::Array(open_now.iter().map(|o| o.1.clone()).collect()))?;
        }
        empty = if open_now.is_empty() { empty + 1 } else { 0 };
        // A printer takes a moment to be ready after it's plugged in; with none for 15 seconds there's nothing to do here.
        if empty > 5 {
            let _ = std::fs::remove_file(NOW);
            println!("no such printer is plugged in");
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A printer at the other end: answers each whole question it gets.
    #[derive(Default)]
    struct Printer {
        got: Vec<u8>,
        answers: Vec<Vec<u8>>,
        queue: Vec<u8>,
    }
    impl Line for Printer {
        fn send(&mut self, b: &[u8]) -> Result<(), String> {
            self.got.extend(b);
            Ok(())
        }
        fn receive(&mut self) -> Result<Vec<u8>, String> {
            if self.queue.is_empty() && !self.answers.is_empty() {
                self.queue = self.answers.remove(0);
            }
            if self.queue.is_empty() {
                return Err("nothing more".into());
            }
            let n = self.queue.len().min(7); // in small pieces
            Ok(self.queue.drain(..n).collect())
        }
    }

    #[test]
    fn questions_and_answers_go_through_whole() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut p = Printer { answers: vec![
                b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n3;x=1\r\n\r\n!\r\n0\r\n\r\n".to_vec(),
                b"HTTP/1.1 404 No\r\nContent-Length: 4\r\n\r\ngone".to_vec(),
            ], ..Default::default() };
            let r = talk(l.accept().unwrap().0, &mut p);
            (r, String::from_utf8(p.got).unwrap())
        });
        let mut c = TcpStream::connect(at).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        c.write_all(b"POST /ipp/print HTTP/1.1\r\nHost: localhost\r\nExpect: 100-continue\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
        let mut b = [0u8; 25];
        c.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"HTTP/1.1 100 Continue\r\n\r\n");
        c.write_all(b"4\r\nab").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        c.write_all(b"cd\r\n0\r\n\r\nGET /eSCL/x HTTP/1.1\r\nConnection: close\r\n\r\n").unwrap();
        let mut all = String::new();
        c.read_to_string(&mut all).unwrap();
        assert!(all.contains("5\r\nhello\r\n3;x=1\r\n\r\n!\r\n0\r\n\r\nHTTP/1.1 404 No") && all.ends_with("gone"), "{all}");
        let (r, got) = t.join().unwrap();
        assert!(r.is_ok());
        assert_eq!(got, "POST /ipp/print HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nabcd\r\n0\r\n\r\nGET /eSCL/x HTTP/1.1\r\nConnection: close\r\n\r\n");
    }

    #[test]
    fn the_same_door_every_time() {
        let mut k = Map::new();
        assert_eq!((port_for(&mut k, "a"), port_for(&mut k, "b"), port_for(&mut k, "a")), (60000, 60001, 60000));
    }

    #[test]
    fn how_a_message_ends() {
        assert_eq!(body("GET / HTTP/1.1\r\n\r\n", None), Body::None);
        assert_eq!(body("HTTP/1.1 200 OK\r\nCONTENT-LENGTH: 12\r\n\r\n", Some("GET")), Body::Length(12));
        assert_eq!(body("HTTP/1.1 200 OK\r\nCONTENT-LENGTH: 12\r\n\r\n", Some("HEAD")), Body::None);
        assert_eq!(body("HTTP/1.0 200 OK\r\n\r\n", Some("GET")), Body::Close);
        assert!(Chunks::default().take(b"zz\r\n").is_err());
        assert!(Chunks::default().take(b"ffffffffffffffff\r\n").is_err());
    }
}
