//! Reading a PC's game streamer's reply to the end.
//!
//! The owner, Dec 9, 2026: his laptop said "chris-hearth's game streamer gave back an empty answer while letting this
//! device in", every time. Sunshine holds the first pairing request open until the PIN arrives and then answers with
//! a status line only (`HTTP/1.1 200 OK`, no Content-Length, nothing else), the answer itself, and closes the
//! connection. Moonlight's Rust client takes a reply with no Content-Length as finished and empty the moment the
//! headers are in, so the answer was thrown away and the device unpaired 3 ms later. A reply with no length ends when
//! the connection closes (HTTP/1.1), and that is how this reads it. No timers of its own, nothing written to a log.

/// A reply as far as it has arrived: `Ok(None)` = keep reading; `Ok(Some((status, body)))` = all of it.
/// `closed`: the PC has closed the connection.
pub fn reply(raw: &[u8], closed: bool) -> Result<Option<(u16, Vec<u8>)>, String> {
    let Some(head_end) = find(raw, b"\r\n\r\n") else {
        return if closed { Err("the PC closed the connection before answering".into()) } else { Ok(None) };
    };
    let head = String::from_utf8_lossy(&raw[..head_end]);
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap_or("");
    let code: u16 = status.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or_else(|| "the PC's answer isn't a web answer".to_string())?;
    if !status.starts_with("HTTP/") {
        return Err("the PC's answer isn't a web answer".into());
    }
    let (mut length, mut chunked) = (None, false);
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "content-length" {
            length = v.parse::<usize>().ok();
        } else if k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked") {
            chunked = true;
        }
    }
    let body = &raw[head_end + 4..];
    if chunked {
        return match unchunk(body) {
            Some(b) => Ok(Some((code, b))),
            None if closed => Err("the PC closed the connection in the middle of its answer".into()),
            None => Ok(None),
        };
    }
    match length {
        Some(n) if body.len() >= n => Ok(Some((code, body[..n].to_vec()))),
        Some(_) if closed => Err("the PC closed the connection in the middle of its answer".into()),
        Some(_) => Ok(None),
        // No length given: the answer is everything up to the PC closing the connection.
        None if closed => Ok(Some((code, body.to_vec()))),
        None => Ok(None),
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// A chunked body put back together, or None while its last (empty) chunk hasn't arrived.
fn unchunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let eol = find(b, b"\r\n")?;
        let size_text = std::str::from_utf8(&b[..eol]).ok()?;
        let n = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        b = &b[eol + 2..];
        if n == 0 {
            return Some(out);
        }
        if b.len() < n + 2 {
            return None;
        }
        out.extend_from_slice(&b[..n]);
        b = &b[n + 2..];
    }
}

/// The request line and headers for a GET of `path_and_query` at `hostport`.
pub fn get(path_and_query: &str, hostport: &str) -> String {
    format!("GET {path_and_query} HTTP/1.1\r\nHost: {hostport}\r\nUser-Agent: Hearth PC Remote Play\r\nAccept: */*\r\nConnection: close\r\n\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Sunshine 2026.914 sent the owner's PC for the held pairing request (Dec 9; the certificate shortened).
    const HELD: &[u8] = b"HTTP/1.1 200 OK\r\n\r\n<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<root status_code=\"200\"><paired>1</paired><plaincert>2d2d2d2d2d424547494e</plaincert></root>";

    #[test]
    fn a_reply_with_no_length_is_read_until_the_pc_closes() {
        // the bug: this was taken as finished, with an empty body, as soon as the status line was in
        assert_eq!(reply(HELD, false), Ok(None));
        assert_eq!(reply(&HELD[..19], false), Ok(None));
        let (code, body) = reply(HELD, true).unwrap().unwrap();
        assert_eq!(code, 200);
        let text = String::from_utf8(body).unwrap();
        assert!(text.starts_with("<?xml") && text.contains("<paired>1</paired>") && text.ends_with("</root>"), "{text}");
    }

    #[test]
    fn it_arrives_in_pieces_and_late() {
        // 2.2 KB comes as more than one piece through Hearth Link; every piece but the last says "keep reading"
        for cut in [1, 10, 18, 19, 40, HELD.len() - 1] {
            assert_eq!(reply(&HELD[..cut], false), Ok(None), "cut at {cut}");
        }
    }

    #[test]
    fn a_reply_with_a_length_ends_at_its_length() {
        let r = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
        assert_eq!(reply(r, false), Ok(Some((200, b"hello".to_vec()))));
        assert_eq!(reply(&r[..r.len() - 2], false), Ok(None));
        assert!(reply(&r[..r.len() - 2], true).unwrap_err().contains("middle of its answer"));
        // header names in any case
        assert_eq!(reply(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n", false), Ok(Some((404, vec![]))));
    }

    #[test]
    fn a_chunked_reply_is_put_back_together() {
        let r = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n";
        assert_eq!(reply(r, false), Ok(Some((200, b"abcde".to_vec()))));
        assert_eq!(reply(&r[..r.len() - 6], false), Ok(None));
    }

    #[test]
    fn nothing_at_all_is_said_plainly() {
        assert!(reply(b"", true).unwrap_err().contains("before answering"));
        assert!(reply(b"hello\r\n\r\n", true).unwrap_err().contains("isn't a web answer"));
        assert_eq!(reply(b"HTTP/1.1 200", false), Ok(None));
    }

    #[test]
    fn the_request_asks_the_pc_to_close_when_done() {
        let g = get("/pair?uniqueid=1&phrase=getservercert", "127.77.69.223:47989");
        assert!(g.starts_with("GET /pair?uniqueid=1&phrase=getservercert HTTP/1.1\r\nHost: 127.77.69.223:47989\r\n"));
        assert!(g.contains("Connection: close\r\n") && g.ends_with("\r\n\r\n"));
    }
}
