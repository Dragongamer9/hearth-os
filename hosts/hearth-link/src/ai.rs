//! Local AI over Hearth Link: a Hearth device with a strong graphics card runs a local model server you installed
//! yourself (Ollama, or llama.cpp's llama-server, or anything else that speaks Ollama's or OpenAI's HTTP API on this
//! device), and your other paired devices use it as if it ran on them.
//!
//! - **On the device with the model** (off by default): Settings › Hearth Link › Local AI › Share this device's AI
//!   (`ai.set {serve, backend}`). `backend` is the server's address on that device, only ever this device itself
//!   (`http://127.0.0.1:11434`, Ollama's, by default; llama-server is usually `:8080`). Nothing is opened on the
//!   network: paired devices reach it over Hearth Link's encrypted connection.
//! - **On another device** (`ai.use {server}`): Hearth Link listens on `http://127.0.0.1:11435` (or another free
//!   port, said in the answer) on that device only, and passes each request to the shared device. Apps point at that
//!   address as they would at a local Ollama or OpenAI-compatible server.
//! - Only model use goes through: GET and POST under `/api/` and `/v1/` (and `/`), never the requests that manage
//!   models (`/api/pull`, `/api/push`, `/api/delete`, `/api/create`, `/api/copy`, `/api/blobs`). A request's body is
//!   at most 8 MB, an answer at most 32 MB.
//! - This first version answers each request whole: a streamed answer (Ollama streams by default) arrives all at
//!   once, when the model has finished.
//!
//! Between devices: ai.info, ai.http {method, path, body, ctype}. From the UI: ai.status, ai.set, ai.use, ai.stop.

use crate::node::Node;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub const DEFAULT_BACKEND: &str = "http://127.0.0.1:11434";
/// The address apps on a device use (one more than Ollama's own, so both can be on one device).
pub const LOCAL_PORT: u16 = 11435;
pub const MAX_BODY: usize = 8 << 20;
pub const MAX_ANSWER: usize = 32 << 20;
/// A model can take a while to answer.
const ANSWER_WAIT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiConfig {
    pub serve: bool,
    pub backend: String,
    /// Paired devices you stopped from using this device's AI (Settings › AI › Stop). Empty: every paired device of
    /// yours may, as before.
    pub stopped: Vec<String>,
}

impl Default for AiConfig { fn default() -> Self { AiConfig { serve: false, backend: DEFAULT_BACKEND.into(), stopped: Vec::new() } } }

/// Who used this device's AI (Settings › AI: each device using it, what for and when it last asked): kept in memory
/// only, since Hearth Link started; nothing of what was asked is kept.
#[derive(Debug, Clone, Default)]
struct Use { last: u64, model: String, asks: u64 }
fn uses() -> &'static Mutex<std::collections::HashMap<String, Use>> {
    static U: OnceLock<Mutex<std::collections::HashMap<String, Use>>> = OnceLock::new();
    U.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}
fn now_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
/// The model a request names ("model" in its JSON body), for the list; empty when it names none.
pub fn model_in(body: &str) -> String {
    serde_json::from_str::<Value>(body).ok().and_then(|v| v["model"].as_str().map(|m| m.chars().take(80).collect())).unwrap_or_default()
}

impl AiConfig {
    pub fn load(dir: &Path) -> AiConfig { std::fs::read(dir.join("ai.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, dir: &Path) -> Result<(), String> { crate::write_atomic(&dir.join("ai.json"), serde_json::to_string_pretty(self).unwrap().as_bytes()) }
}

/// The model server's address: only plain http on this device itself (127.0.0.1, localhost or [::1]) with a port.
pub fn backend_addr(url: &str) -> Option<(String, u16)> {
    let rest = url.trim().strip_prefix("http://")?.trim_end_matches('/');
    if rest.contains('/') || rest.contains('@') { return None; }
    let (host, port) = rest.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let host = match host { "127.0.0.1" | "localhost" => "127.0.0.1", "[::1]" => "::1", _ => return None };
    Some((host.to_string(), port))
}

/// Requests that use a model (never the ones that download, upload, change or delete models).
pub fn path_ok(method: &str, path: &str) -> bool {
    if !matches!(method, "GET" | "POST") || path.len() > 512 || !path.starts_with('/') { return false; }
    if path.chars().any(|c| c.is_whitespace() || c.is_control()) || path.contains("..") || path.contains('\\') { return false; }
    let p = path.split('?').next().unwrap_or("");
    const NEVER: [&str; 6] = ["/api/pull", "/api/push", "/api/delete", "/api/create", "/api/copy", "/api/blobs"];
    if NEVER.iter().any(|n| p == *n || p.starts_with(&format!("{n}/"))) { return false; }
    p == "/" || p.starts_with("/api/") || p.starts_with("/v1/")
}

/// A request's head: (method, path, headers with lower-case names).
pub fn parse_head(head: &[u8]) -> Option<(String, String, Vec<(String, String)>)> {
    let text = std::str::from_utf8(head).ok()?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path, ver) = (first.next()?.to_string(), first.next()?.to_string(), first.next()?);
    if !ver.starts_with("HTTP/1.") { return None; }
    let headers = lines.filter(|l| !l.is_empty()).filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))).collect();
    Some((method, path, headers))
}

pub fn header<'a>(h: &'a [(String, String)], name: &str) -> Option<&'a str> { h.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()) }

/// A chunked body, put back together.
pub fn dechunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let end = b.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&b[..end]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        b = &b[end + 2..];
        if size == 0 { return Some(out); }
        if b.len() < size + 2 { return None; }
        out.extend_from_slice(&b[..size]);
        b = &b[size + 2..];
    }
}

/// A whole answer from the model server: (status, content type, body).
pub fn parse_response(b: &[u8]) -> Result<(u16, String, Vec<u8>), String> {
    let end = b.windows(4).position(|w| w == b"\r\n\r\n").ok_or("The AI server's answer was cut off")?;
    let head = std::str::from_utf8(&b[..end]).map_err(|_| "The AI server's answer wasn't readable")?;
    let mut lines = head.split("\r\n");
    let status: u16 = lines.next().and_then(|l| l.split(' ').nth(1)).and_then(|s| s.parse().ok()).ok_or("The AI server's answer wasn't HTTP")?;
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))).collect();
    let ctype = header(&headers, "content-type").unwrap_or("application/json").to_string();
    let rest = &b[end + 4..];
    let body = if header(&headers, "transfer-encoding").map(|t| t.to_ascii_lowercase().contains("chunked")).unwrap_or(false) {
        dechunk(rest).ok_or("The AI server's answer was cut off")?
    } else if let Some(n) = header(&headers, "content-length").and_then(|n| n.parse::<usize>().ok()) {
        rest.get(..n).ok_or("The AI server's answer was cut off")?.to_vec()
    } else { rest.to_vec() };
    Ok((status, ctype, body))
}

pub fn reason(status: u16) -> &'static str {
    match status { 200 => "OK", 201 => "Created", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 413 => "Payload Too Large", 500 => "Internal Server Error", 502 => "Bad Gateway", 503 => "Service Unavailable", _ => "Status" }
}

pub fn http_answer(status: u16, ctype: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status} {}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reason(status), body.len()).into_bytes();
    out.extend_from_slice(body);
    out
}

/// One request to the model server on this device, its whole answer.
pub(crate) async fn backend_call(backend: &str, method: &str, path: &str, ctype: &str, body: &[u8]) -> Result<(u16, String, Vec<u8>), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (host, port) = backend_addr(backend).ok_or("The AI server's address must be on this device (http://127.0.0.1:port)")?;
    let mut s = tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect((host.as_str(), port))).await
        .map_err(|_| "The AI server didn't answer".to_string())?.map_err(|_| "The AI server isn't running on that device (is Ollama or llama-server started?)".to_string())?;
    let hosthdr = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    let head = format!("{method} {path} HTTP/1.1\r\nHost: {hosthdr}\r\nAccept: */*\r\nConnection: close\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n\r\n", body.len());
    s.write_all(head.as_bytes()).await.map_err(|e| e.to_string())?;
    s.write_all(body).await.map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 << 10];
    let read = async {
        loop {
            let n = s.read(&mut buf).await.map_err(|e| e.to_string())?;
            if n == 0 { return Ok::<(), String>(()); }
            out.extend_from_slice(&buf[..n]);
            if out.len() > MAX_ANSWER + 65536 { return Err("The AI server's answer is too big".to_string()); }
        }
    };
    tokio::time::timeout(ANSWER_WAIT, read).await.map_err(|_| "The AI server took too long".to_string())??;
    parse_response(&out)
}

/// The models the server has: Ollama's /api/tags, or the OpenAI-style /v1/models.
async fn models(backend: &str) -> Result<Vec<String>, String> {
    if let Ok((200, _, b)) = backend_call(backend, "GET", "/api/tags", "application/json", b"").await {
        if let Ok(v) = serde_json::from_slice::<Value>(&b) {
            if let Some(m) = v["models"].as_array() { return Ok(m.iter().filter_map(|x| x["name"].as_str().map(str::to_string)).collect()); }
        }
    }
    let (st, _, b) = backend_call(backend, "GET", "/v1/models", "application/json", b"").await?;
    if st != 200 { return Err(format!("The AI server said {st}")); }
    let v: Value = serde_json::from_slice(&b).map_err(|_| "The AI server's model list wasn't readable".to_string())?;
    Ok(v["data"].as_array().map(|d| d.iter().filter_map(|x| x["id"].as_str().map(str::to_string)).collect()).unwrap_or_default())
}

/// The graphics memory of this device's biggest card (AMD and Intel report it in sysfs), for the device list.
/// A connection refused because the device answering isn't the one paired (TLS: its key isn't the one pinned at
/// pairing, which rustls says as UnknownIssuer), not because it's off or away.
pub fn cert_mismatch(e: &str) -> bool {
    e.contains("UnknownIssuer") || e.contains("invalid peer certificate") || e.contains("certificate verify failed")
}

fn vram() -> Option<u64> {
    std::fs::read_dir("/sys/class/drm").ok()?.flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("device/mem_info_vram_total")).ok()?.trim().parse::<u64>().ok())
        .max()
}

struct Using { server: String, name: String, port: u16, task: tokio::task::JoinHandle<()> }

/// Where each answer through this device's local address came from (Hearth Memory's "Send the heavy work instead":
/// Ithil's model there, or here when the link is down): (answers, total ms, last ms), the last route and why it
/// wasn't there. Kept in memory only.
#[derive(Default, Clone)]
pub struct Routes { pub there: (u64, u64, u64), pub here: (u64, u64, u64), pub last: &'static str, pub why: String, pub at: u64 }
pub fn routes() -> &'static Mutex<Routes> { static R: OnceLock<Mutex<Routes>> = OnceLock::new(); R.get_or_init(|| Mutex::new(Routes::default())) }
fn note_route(there: bool, ms: u64, why: &str) {
    let mut r = crate::lock(routes());
    let slot = if there { &mut r.there } else { &mut r.here };
    slot.0 += 1;
    slot.1 += ms;
    slot.2 = ms;
    r.last = if there { "there" } else { "here" };
    r.why = why.to_string();
    r.at = now_secs();
}
pub fn routes_json() -> Value {
    let r = crate::lock(routes()).clone();
    let avg = |x: (u64, u64, u64)| if x.0 > 0 { json!(x.1 / x.0) } else { Value::Null };
    json!({"there": {"answers": r.there.0, "avgMs": avg(r.there), "lastMs": r.there.2}, "here": {"answers": r.here.0, "avgMs": avg(r.here), "lastMs": r.here.2}, "last": r.last, "why": r.why, "at": r.at})
}

/// A model answer from the device it was sent to failed to arrive (it's off, asleep, the link dropped, or it doesn't
/// share its AI): the answer this device gives instead.
pub fn unreachable_answer(name: &str, why: &str) -> Vec<u8> {
    http_answer(503, "text/plain", format!("Ithil's model couldn't be reached on {name} ({why}), and this device has no model of its own to answer with. Try again in Hearth Memory once {name} is on.").as_bytes())
}

/// The work went to `server` and came back badly: worth answering here instead (only when it didn't get there).
pub fn should_fall_back(status: u16, body: &str) -> bool {
    status == 502 || status == 503 || status == 504 || body.contains("doesn't share its AI")
}
/// The device this one's local AI address passes to now (None: not passing anywhere).
pub fn using_server() -> Option<String> { crate::lock(using()).as_ref().map(|u| u.server.clone()) }
fn using() -> &'static Mutex<Option<Using>> { static U: OnceLock<Mutex<Option<Using>>> = OnceLock::new(); U.get_or_init(|| Mutex::new(None)) }

impl Node {
    fn ai_cfg(&self) -> AiConfig { AiConfig::load(&self.dir) }

    pub async fn ai_answer(self: Arc<Self>, peer: &str, op: &str, req: &Value) -> Result<Value, String> {
        let c = self.ai_cfg();
        match op {
            "ai.info" => {
                if !c.serve { return Ok(json!({"serving": false, "name": self.name()})); }
                let m = models(&c.backend).await;
                Ok(json!({"serving": true, "name": self.name(), "kind": self.kind, "vram": vram(), "models": m.as_ref().ok(), "error": m.err()}))
            }
            "ai.http" => {
                if !c.serve { return Err(format!("{} doesn't share its AI (Settings › Hearth Link › Local AI)", self.name())); }
                if c.stopped.iter().any(|x| x == peer) { return Ok(json!({"status": 403, "ctype": "text/plain", "body": format!("{} stopped this device from using its AI (Settings › AI)", self.name())})); }
                {
                    let body = req["body"].as_str().unwrap_or("");
                    let m = model_in(body);
                    let mut u = crate::lock(uses());
                    let e = u.entry(peer.to_string()).or_default();
                    e.last = now_secs();
                    e.asks += 1;
                    if !m.is_empty() { e.model = m; }
                }
                let method = req["method"].as_str().unwrap_or("GET");
                let path = req["path"].as_str().unwrap_or("");
                if !path_ok(method, path) { return Ok(json!({"status": 403, "ctype": "text/plain", "body": "Not shared over Hearth Link"})); }
                let body = req["body"].as_str().unwrap_or("");
                if body.len() > MAX_BODY { return Ok(json!({"status": 413, "ctype": "text/plain", "body": "Too big"})); }
                let ctype = req["ctype"].as_str().filter(|t| t.len() < 200 && !t.contains('\r') && !t.contains('\n')).unwrap_or("application/json");
                match backend_call(&c.backend, method, path, ctype, body.as_bytes()).await {
                    Ok((st, ct, b)) => Ok(json!({"status": st, "ctype": ct, "body": String::from_utf8_lossy(&b)})),
                    Err(e) => Ok(json!({"status": 502, "ctype": "text/plain", "body": e})),
                }
            }
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    /// The local address for apps: each request passed to `server` over Hearth Link.
    pub(crate) async fn ai_listen(self: &Arc<Self>, server: &str) -> Result<u16, String> {
        let want = std::env::var("HEARTH_AI_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(LOCAL_PORT);
        let l = match tokio::net::TcpListener::bind(("127.0.0.1", want)).await { Ok(l) => l, Err(_) => tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| e.to_string())? };
        let port = l.local_addr().map_err(|e| e.to_string())?.port();
        let (n, srv) = (self.clone(), server.to_string());
        let task = tokio::spawn(async move {
            loop {
                let Ok((sock, from)) = l.accept().await else { continue };
                if !from.ip().is_loopback() { continue; }
                let (n, srv) = (n.clone(), srv.clone());
                tokio::spawn(async move { if let Err(e) = n.ai_proxy(sock, &srv).await { eprintln!("hearth-link: ai: {e}"); } });
            }
        });
        let name = crate::lock(&self.peers).get(server).map(|p| p.name.clone()).unwrap_or_default();
        if let Some(old) = crate::lock(using()).replace(Using { server: server.to_string(), name, port, task }) { old.task.abort(); }
        Ok(port)
    }

    /// One app request: read, sent to the shared device, answered.
    async fn ai_proxy(self: Arc<Self>, mut sock: tokio::net::TcpStream, server: &str) -> Result<(), String> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut buf = Vec::new();
        let mut tmp = vec![0u8; 64 << 10];
        let head_end = loop {
            let n = tokio::time::timeout(Duration::from_secs(30), sock.read(&mut tmp)).await.map_err(|_| "closed".to_string())?.map_err(|e| e.to_string())?;
            if n == 0 { return Ok(()); }
            buf.extend_from_slice(&tmp[..n]);
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break p; }
            if buf.len() > 64 << 10 { return sock.write_all(&http_answer(400, "text/plain", b"Bad request")).await.map_err(|e| e.to_string()); }
        };
        let Some((method, path, headers)) = parse_head(&buf[..head_end]) else { return sock.write_all(&http_answer(400, "text/plain", b"Bad request")).await.map_err(|e| e.to_string()) };
        if !path_ok(&method, &path) { return sock.write_all(&http_answer(403, "text/plain", b"Not shared over Hearth Link")).await.map_err(|e| e.to_string()); }
        let len = header(&headers, "content-length").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
        if len > MAX_BODY || header(&headers, "transfer-encoding").is_some() { return sock.write_all(&http_answer(413, "text/plain", b"Send a body of at most 8 MB with a Content-Length")).await.map_err(|e| e.to_string()); }
        let mut body = buf[head_end + 4..].to_vec();
        while body.len() < len {
            let n = tokio::time::timeout(Duration::from_secs(30), sock.read(&mut tmp)).await.map_err(|_| "closed".to_string())?.map_err(|e| e.to_string())?;
            if n == 0 { return Ok(()); }
            body.extend_from_slice(&tmp[..n]);
        }
        body.truncate(len);
        let ctype = header(&headers, "content-type").unwrap_or("application/json").to_string();
        let req = json!({"op": "ai.http", "method": method, "path": path, "ctype": ctype, "body": String::from_utf8_lossy(&body)});
        let t0 = std::time::Instant::now();
        let there = match tokio::time::timeout(ANSWER_WAIT, self.request(server, &req)).await {
            Ok(Ok(v)) => Ok((v["status"].as_u64().unwrap_or(502) as u16, v["ctype"].as_str().filter(|t| !t.contains('\r') && !t.contains('\n')).unwrap_or("application/json").to_string(), v["body"].as_str().unwrap_or("").to_string())),
            Ok(Err(e)) => Err(e.trim_start_matches("connection: ").to_string()),
            Err(_) => Err("it took too long".to_string()),
        };
        let out = match there {
            Ok((st, ct, b)) if !should_fall_back(st, &b) => { note_route(true, t0.elapsed().as_millis() as u64, ""); http_answer(st, &ct, b.as_bytes()) }
            other => {
                // Not there: answered here when this device has a model server of its own (the conversation never
                // stopped), else said plainly.
                let why = match &other { Ok((_, _, b)) => b.chars().take(160).collect::<String>(), Err(e) => e.clone() };
                let name = crate::lock(&self.peers).get(server).map(|p| p.name.clone()).unwrap_or_else(|| "the other device".into());
                let t1 = std::time::Instant::now();
                match backend_call(DEFAULT_BACKEND, &method, &path, &ctype, &body).await {
                    Ok((st, ct, b)) => { note_route(false, t1.elapsed().as_millis() as u64, &why); http_answer(st, &ct, &b) }
                    Err(_) => { crate::lock(routes()).why = why.clone(); unreachable_answer(&name, &why) }
                }
            }
        };
        sock.write_all(&out).await.map_err(|e| e.to_string())?;
        let _ = sock.shutdown().await;
        Ok(())
    }

    pub async fn ai_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "ai.status" => {
                let c = self.ai_cfg();
                let peers: Vec<String> = crate::lock(&self.peers).mine().map(|p| p.id.clone()).collect();
                let mut set = tokio::task::JoinSet::new();
                for id in peers {
                    let n = self.clone();
                    set.spawn(async move { let r = tokio::time::timeout(Duration::from_secs(6), n.request(&id, &json!({"op": "ai.info"}))).await; (id, r) });
                }
                let mut servers = Vec::new();
                // the paired devices that didn't answer, and whether that's because the one answering couldn't be
                // confirmed as yours (its certificate didn't match: pair it again), for Settings › AI
                let mut unreached = Vec::new();
                let pnames: std::collections::HashMap<String, String> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
                while let Some(r) = set.join_next().await {
                    match r {
                        Ok((id, Ok(Ok(mut v)))) => { if v["serving"] == true { v["id"] = json!(id); servers.push(v); } }
                        Ok((id, Ok(Err(e)))) => unreached.push(json!({"id": id, "name": pnames.get(&id).cloned().unwrap_or_default(), "mismatch": cert_mismatch(&e)})),
                        Ok((id, Err(_))) => unreached.push(json!({"id": id, "name": pnames.get(&id).cloned().unwrap_or_default(), "mismatch": false})),
                        _ => {}
                    }
                }
                let here = if c.serve { let m = models(&c.backend).await; json!({"models": m.as_ref().ok(), "error": m.err(), "vram": vram()}) } else { Value::Null };
                let u = crate::lock(using()).as_ref().map(|u| json!({"server": u.server, "name": u.name, "port": u.port, "url": format!("http://127.0.0.1:{}", u.port)}));
                let names: std::collections::HashMap<String, String> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone())).collect();
                let mut clients: Vec<Value> = crate::lock(uses()).iter().map(|(id, x)| json!({"id": id, "name": names.get(id).cloned().unwrap_or_else(|| id.clone()), "last": x.last, "model": x.model, "asks": x.asks, "stopped": c.stopped.contains(id)})).collect();
                clients.sort_by(|a, b| b["last"].as_u64().cmp(&a["last"].as_u64()));
                Ok(json!({"serve": c.serve, "backend": c.backend, "here": here, "servers": servers, "unreached": unreached, "using": u, "clients": clients, "stopped": c.stopped, "now": now_secs(), "routes": routes_json()}))
            }
            "ai.set" => {
                let mut c = self.ai_cfg();
                if let Some(b) = a["backend"].as_str() {
                    let b = b.trim();
                    let b = if b.is_empty() { DEFAULT_BACKEND.to_string() } else { b.to_string() };
                    if backend_addr(&b).is_none() { return Err("Use the AI server's address on this device, like http://127.0.0.1:11434".into()); }
                    c.backend = b;
                }
                if let Some(s) = a["serve"].as_bool() { c.serve = s; }
                // Stop / let again one paired device use this device's AI (Settings › AI › Stop).
                if let Some(id) = a["stop"].as_str() {
                    if !crate::lock(&self.peers).is_mine(id) { return Err("Not a paired device".into()); }
                    if !c.stopped.iter().any(|x| x == id) { c.stopped.push(id.to_string()); }
                }
                if let Some(id) = a["allow"].as_str() { c.stopped.retain(|x| x != id); }
                c.save(&self.dir)?;
                eprintln!("hearth-link: ai: sharing this device's AI {}", if c.serve { "on" } else { "off" });
                Ok(json!({"serve": c.serve, "backend": c.backend}))
            }
            "ai.use" => {
                let server = a["server"].as_str().filter(|s| !s.is_empty()).ok_or("Missing 'server'")?.to_string();
                if !crate::lock(&self.peers).is_mine(&server) { return Err("Not a paired device".into()); }
                let port = self.ai_listen(&server).await?;
                eprintln!("hearth-link: ai: using {server}'s AI at 127.0.0.1:{port}");
                Ok(json!({"port": port, "url": format!("http://127.0.0.1:{port}")}))
            }
            "ai.stop" => { if let Some(u) = crate::lock(using()).take() { u.task.abort(); } Ok(json!({"ok": true})) }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_certificate_that_isnt_your_device_is_told_apart_from_offline() {
        assert!(cert_mismatch("Can't reach Desktop: the cryptographic handshake failed: error 48: invalid peer certificate: UnknownIssuer"));
        assert!(!cert_mismatch("Can't reach Desktop (it's off, asleep or offline)"));
        assert!(!cert_mismatch("connection lost"));
    }

    #[test]
    fn only_this_devices_own_server() {
        assert_eq!(backend_addr("http://127.0.0.1:11434"), Some(("127.0.0.1".into(), 11434)));
        assert_eq!(backend_addr("http://localhost:8080/"), Some(("127.0.0.1".into(), 8080)));
        assert_eq!(backend_addr("http://[::1]:8080"), Some(("::1".into(), 8080)));
        for bad in ["http://192.168.1.5:11434", "https://127.0.0.1:11434", "http://127.0.0.1", "http://127.0.0.1:0", "http://127.0.0.1:11434/x",
                    "http://user@127.0.0.1:1", "http://evil.com:80", "ftp://127.0.0.1:21", "http://127.0.0.1.evil.com:80"] {
            assert!(backend_addr(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_using_models_goes_through() {
        assert!(path_ok("POST", "/api/generate") && path_ok("POST", "/api/chat") && path_ok("GET", "/api/tags"));
        assert!(path_ok("POST", "/v1/chat/completions") && path_ok("GET", "/v1/models") && path_ok("GET", "/"));
        for (m, p) in [("POST", "/api/pull"), ("POST", "/api/delete"), ("DELETE", "/api/delete"), ("POST", "/api/push"), ("POST", "/api/create"),
                       ("POST", "/api/copy"), ("POST", "/api/blobs/sha256:x"), ("PUT", "/api/generate"), ("GET", "/etc/passwd"), ("GET", "/api/../x"),
                       ("GET", "api/tags"), ("GET", "/api/ tags"), ("GET", "/metrics")] {
            assert!(!path_ok(m, p), "{m} {p}");
        }
        assert!(path_ok("GET", "/api/tags?x=1"));
    }

    #[test]
    fn http_pieces() {
        let (m, p, h) = parse_head(b"POST /api/chat HTTP/1.1\r\nHost: x\r\nContent-Length: 12\r\nContent-Type: application/json").unwrap();
        assert_eq!((m.as_str(), p.as_str()), ("POST", "/api/chat"));
        assert_eq!(header(&h, "content-length"), Some("12"));
        assert!(parse_head(b"garbage").is_none());
        assert_eq!(dechunk(b"5\r\nhello\r\n6;x=y\r\n world\r\n0\r\n\r\n").unwrap(), b"hello world");
        assert!(dechunk(b"5\r\nhel").is_none(), "cut off");
        let (st, ct, b) = parse_response(b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{}\n\r\n0\r\n\r\n").unwrap();
        assert_eq!((st, ct.as_str(), b.as_slice()), (200, "application/x-ndjson", &b"{}\n"[..]));
        let (st, _, b) = parse_response(b"HTTP/1.0 404 Not Found\r\nContent-Length: 2\r\n\r\nnoEXTRA").unwrap();
        assert_eq!((st, b.as_slice()), (404, &b"no"[..]));
        let a = http_answer(200, "application/json", b"{}");
        assert!(a.starts_with(b"HTTP/1.1 200 OK\r\n") && a.ends_with(b"\r\n\r\n{}"));
        assert!(String::from_utf8_lossy(&a).contains("Content-Length: 2\r\n"));
    }

    #[test]
    fn heavy_work_falls_back_here_only_when_it_didnt_get_there() {
        assert!(should_fall_back(502, "Can't reach chris-hearth"));
        assert!(should_fall_back(200, "chris-hearth doesn't share its AI (Settings › Hearth Link › Local AI)"));
        assert!(!should_fall_back(200, "{\"response\":\"hi\"}"));
        assert!(!should_fall_back(404, "model not found"), "an answer from there stays there's");
        let a = String::from_utf8(unreachable_answer("chris-hearth", "it's off")).unwrap();
        assert!(a.starts_with("HTTP/1.1 503") && a.contains("Try again in Hearth Memory"));
        note_route(true, 1200, "");
        note_route(false, 9000, "it's off");
        let r = routes_json();
        assert_eq!(r["last"], "here");
        assert!(r["there"]["answers"].as_u64().unwrap() >= 1 && r["here"]["avgMs"].as_u64().is_some());
    }

    #[test]
    fn settings_off_by_default() {
        let d = tempfile::tempdir().unwrap();
        let c = AiConfig::load(d.path());
        assert!(!c.serve, "off by default");
        assert_eq!(c.backend, DEFAULT_BACKEND);
        AiConfig { serve: true, backend: "http://127.0.0.1:8080".into(), stopped: Vec::new() }.save(d.path()).unwrap();
        assert!(AiConfig::load(d.path()).serve);
    }

    #[test]
    fn who_used_it_and_stopped_devices() {
        assert_eq!(model_in(r#"{"model":"qwen3:30b-a3b","messages":[]}"#), "qwen3:30b-a3b");
        assert_eq!(model_in("not json"), "");
        // A file from before "stopped" existed still loads, with nobody stopped.
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("ai.json"), r#"{"serve": true, "backend": "http://127.0.0.1:11434"}"#).unwrap();
        let c = AiConfig::load(d.path());
        assert!(c.serve && c.stopped.is_empty());
    }
}
