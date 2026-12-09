//! The client this app talks to a PC's game streamer with: Moonlight's own (`StdClient`) for everything signed and
//! encrypted, and Hearth's own reader for the plain requests (`reply.rs`), because Moonlight's throws away an answer
//! that comes with no Content-Length, which is exactly how Sunshine answers the first pairing step (the owner's
//! Dec 9 "gave back an empty answer"). Same requests, same timeouts (10 seconds; 90 for the step that waits on the
//! PIN); nothing is written to a log.

use crate::reply;
use moonlight_common::error::Error;
use moonlight_common::http::client::blocking_client::RequestClient;
use moonlight_common::http::client::std::StdClient;
use moonlight_common::http::{ClientInfo, Endpoint, Request, TextResponse};
use pem::Pem;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::str::FromStr;
use std::time::{Duration, Instant};

const SHORT: Duration = Duration::from_secs(10);
const LONG: Duration = Duration::from_secs(90);

#[derive(Debug, Clone)]
pub struct HearthClient {
    inner: StdClient,
    timeout: Duration,
}

fn timed(e: std::io::Error) -> Error {
    if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) {
        Error::ConnectionTimeout
    } else {
        Error::Io(e)
    }
}

fn other(why: String) -> Error {
    let b: Box<dyn std::error::Error + Send + Sync> = why.into();
    Error::Other(b)
}

/// One plain GET, read to its real end (its length, its last chunk, or the PC closing the connection).
fn fetch(hostport: &str, path_and_query: &str, timeout: Duration) -> Result<Vec<u8>, Error> {
    let until = Instant::now() + timeout;
    let left = || until.saturating_duration_since(Instant::now());
    let addr = hostport.to_socket_addrs().map_err(Error::Io)?.next().ok_or_else(|| other(format!("no address for {hostport}")))?;
    let mut s = TcpStream::connect_timeout(&addr, left().max(Duration::from_millis(1))).map_err(timed)?;
    let _ = s.set_nodelay(true);
    let _ = s.set_write_timeout(Some(left().max(Duration::from_millis(1))));
    s.write_all(reply::get(path_and_query, hostport).as_bytes()).map_err(timed)?;
    let mut raw = Vec::with_capacity(4096);
    let mut buf = [0u8; 4096];
    loop {
        let t = left();
        if t.is_zero() {
            return Err(Error::ConnectionTimeout);
        }
        let _ = s.set_read_timeout(Some(t));
        let closed = match s.read(&mut buf) {
            Ok(0) => true,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                false
            }
            // a PC that drops the connection after its answer has still answered
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => true,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(timed(e)),
        };
        match reply::reply(&raw, closed) {
            Ok(Some((_, body))) => return Ok(body),
            Ok(None) => {}
            Err(_) if closed && raw.is_empty() => return Err(Error::ConnectionFailed),
            Err(why) => return Err(other(why)),
        }
    }
}

impl RequestClient for HearthClient {
    fn with_defaults() -> Result<Self, Error> {
        Ok(Self { inner: StdClient::with_defaults()?, timeout: SHORT })
    }
    fn with_defaults_long_timeout() -> Result<Self, Error> {
        Ok(Self { inner: StdClient::with_defaults_long_timeout()?, timeout: LONG })
    }
    fn with_certificates(client_private_key: &Pem, client_certificate: &Pem, server_certificate: &Pem) -> Result<Self, Error> {
        Ok(Self { inner: StdClient::with_certificates(client_private_key, client_certificate, server_certificate)?, timeout: SHORT })
    }

    fn send_http<E>(&self, client_info: ClientInfo, hostport: &str, request: &E::Request) -> Result<E::Response, Error>
    where
        E: Endpoint,
        E::Response: TextResponse,
    {
        // the same address Moonlight's client asks for: the path, this device's ids, then the request's own values
        let mut query = String::new();
        client_info.append_query_params(&mut query).map_err(|e| other(e.to_string()))?;
        request.append_query_params(&mut query).map_err(|e| other(e.to_string()))?;
        let body = fetch(hostport, &format!("{}?{}", E::path(), query), self.timeout)?;
        let text = String::from_utf8(body).map_err(|e| other(e.to_string()))?;
        E::Response::from_str(&text)
    }

    fn send_https<E>(&self, client_info: ClientInfo, hostport: &str, request: &E::Request) -> Result<E::Response, Error>
    where
        E: Endpoint,
        E::Response: TextResponse,
    {
        self.inner.send_https::<E>(client_info, hostport, request)
    }

    fn send_https_with_bytes<E>(&self, client_info: ClientInfo, hostport: &str, request: &E::Request) -> Result<E::Response, Error>
    where
        E: Endpoint<Response = Vec<u8>>,
    {
        self.inner.send_https_with_bytes::<E>(client_info, hostport, request)
    }
}
