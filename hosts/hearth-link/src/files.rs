//! Send a file to one of your own devices (Taildrop's replacement; docs/TAILSCALE-MOVE.md, "Hearth Link file sending").
//!
//! - **From the UI** (`files.send {peer, path, wait?}`): `peer` is one of your own devices, by its id, its name or its
//!   `.hearth` name. The file goes over Hearth Link's own connection (end to end encrypted, directly or through the
//!   relay: no Tailscale, no router setting), its BLAKE3 hash checked on the other side before it's kept. It answers at
//!   once with the sending's id (`wait: true` waits for the end); `files.status` lists what was sent and received
//!   lately (in memory only: nothing about it is kept on disk).
//! - **On the other device** (`files.put`, between devices): only from one of your own devices (family.rs lets nothing
//!   else through), only while "Receive files from my devices" is on there (`files.receive {on}`; on unless turned off).
//!   The file lands in Downloads › Hearth Link; a name that's taken gets " (2)", " (3)"; nothing is ever written over.
//!   It's written next to it as a hidden `.part` file first and only renamed once every byte arrived and its hash
//!   matched; a sending that stops halfway leaves nothing behind. A notification says who sent what.
//!
//! On the wire: a stream starts with {"op": "files.put", "name", "size", "hash"} (wire.rs's message), then exactly
//! `size` bytes; the answer is {"saved": name, "bytes"} or {"error"}.

use crate::node::Node;
use crate::wire;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// The biggest file sent this way (a whole game goes through Hearth Link's game copy instead).
pub const MAX_FILE: u64 = 64 << 30;
/// Downloads › this folder.
pub const FOLDER: &str = "Hearth Link";
/// What's read and written at a time.
const PIECE: usize = 1 << 20;
/// What's kept in files.status.
const KEEP: usize = 20;
/// Room kept free on the receiving drive.
const SPARE: u64 = 256 << 20;

/// A file's name as it's kept: no folders, no control characters, no leading dots (never a hidden file), at most 200
/// bytes. None when nothing usable is left (".", "..", empty).
pub fn clean_name(n: &str) -> Option<String> {
    let base = n.rsplit(|c: char| c == '/' || c == '\\').next().unwrap_or("");
    let s: String = base.chars().filter(|c| !c.is_control()).collect();
    let s = s.trim().trim_start_matches('.').trim();
    if s.is_empty() {
        return None;
    }
    let mut out = String::new();
    for c in s.chars() {
        if out.len() + c.len_utf8() > 200 {
            break;
        }
        out.push(c);
    }
    Some(out)
}

/// `name` in `dir`, or "name (2).ext", "name (3).ext"… when it's taken: nothing is ever written over.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 2..10_000 {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem} ({}){ext}", crate::now_ms()))
}

/// Where received files go: Downloads › Hearth Link ($HEARTH_LINK_INBOX for tests).
pub fn inbox(home: &Path) -> PathBuf {
    if let Some(d) = std::env::var_os("HEARTH_LINK_INBOX").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    home.join("Downloads").join(FOLDER)
}

/// The BLAKE3 hash of a file, in hex.
pub fn hash_file(p: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; PIECE];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().to_hex().to_string())
}

/// What a person sees for a size: "12 KB", "3.4 MB", "1.2 GB".
pub fn size_words(b: u64) -> String {
    let f = b as f64;
    if b < 1_000_000 {
        format!("{} KB", ((f / 1000.0).ceil() as u64).max(1))
    } else if b < 1_000_000_000 {
        format!("{:.1} MB", f / 1e6)
    } else {
        format!("{:.1} GB", f / 1e9)
    }
}

#[derive(Default)]
struct Log {
    sent: Vec<Value>,
    got: Vec<Value>,
}

fn log() -> &'static Mutex<Log> {
    static L: OnceLock<Mutex<Log>> = OnceLock::new();
    L.get_or_init(Default::default)
}

fn keep(list: &mut Vec<Value>, v: Value) {
    if let Some(id) = v["id"].as_str() {
        list.retain(|x| x["id"].as_str() != Some(id));
    }
    list.insert(0, v);
    list.truncate(KEEP);
}

/// How long somebody has to say yes to a file before it's turned away (the sender waits a little longer than this).
const ASK_FOR: Duration = Duration::from_secs(90);

/// Asks on the screen whether a file may come. No answer, or nothing here that can ask, is a no.
fn may_it_come(from: &str, name: &str, size: u64) -> bool {
    let program = std::env::var("HEARTH_LINK_ASK").unwrap_or_else(|_| "notify-send".into());
    let wait = format!("{}", ASK_FOR.as_millis());
    let child = std::process::Command::new(program)
        .args(["--wait", "-a", "Hearth", "-t", &wait, "-A", "yes=Take it", "-A", "no=No", &format!("{from} is sending {name}"), &size_words(size)])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
    let Ok(mut child) = child else { return false };
    let by = std::time::Instant::now() + ASK_FOR;
    while std::time::Instant::now() < by {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            _ => break,
        }
    }
    let _ = child.kill();
    use std::io::Read;
    let mut said = String::new();
    if let Some(mut out) = child.stdout.take() { let _ = out.read_to_string(&mut said); }
    let _ = child.wait();
    said.trim() == "yes"
}

fn notify(title: String, body: String) {
    if std::env::var_os("HEARTH_LINK_NO_NOTIFY").is_some() {
        return;
    }
    std::thread::spawn(move || {
        let _ = std::process::Command::new("notify-send").args(["-a", "Hearth", title.as_str(), body.as_str()]).stdin(std::process::Stdio::null()).status();
    });
}

impl Node {
    /// One of your own devices by its id, its name or its `.hearth` name (any case): (id, name).
    pub fn mine_by(&self, who: &str) -> Option<(String, String)> {
        let w = who.trim().trim_end_matches('.').to_lowercase();
        if w.is_empty() {
            return None;
        }
        let hosts = self.net_hosts();
        let ps = crate::lock(&self.peers);
        let found = ps
            .mine()
            .find(|p| p.id == who.trim() || p.name.to_lowercase() == w || hosts.iter().any(|(i, h)| *i == p.id && (format!("{h}.hearth") == w || *h == w)))
            .map(|p| (p.id.clone(), p.name.clone()));
        found
    }

    pub(crate) async fn files_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "files.status" => {
                let l = crate::lock(log());
                Ok(json!({"receive": crate::lock(&self.cfg).files_receive, "folder": inbox(&self.home).to_string_lossy(), "sent": l.sent, "got": l.got}))
            }
            "files.receive" => {
                let on = a["on"].as_bool().ok_or("on: true or false")?;
                let mut c = crate::lock(&self.cfg).clone();
                if c.files_receive != on {
                    c.files_receive = on;
                    c.save(&self.dir)?;
                    *crate::lock(&self.cfg) = c;
                }
                Ok(json!({"receive": on}))
            }
            "files.send" => {
                let who = a["peer"].as_str().unwrap_or("");
                let (id, name) = self.mine_by(who).ok_or("Files go only to your own devices: pick one of them")?;
                let path = PathBuf::from(a["path"].as_str().unwrap_or(""));
                let meta = std::fs::metadata(&path).map_err(|_| "Pick a file to send (that one isn't there any more)".to_string())?;
                if !meta.is_file() {
                    return Err("Pick a file to send (a folder can't be sent this way)".into());
                }
                if meta.len() > MAX_FILE {
                    return Err(format!("That file is {}; files up to {} go this way", size_words(meta.len()), size_words(MAX_FILE)));
                }
                let fname = path.file_name().and_then(|n| n.to_str()).and_then(clean_name).ok_or("That file's name can't be sent")?;
                let job = crate::hex(&crate::random_bytes::<6>());
                let entry = json!({"id": job, "peer": id, "to": name, "name": fname, "bytes": meta.len(), "state": "sending", "at": crate::now_ms()});
                keep(&mut crate::lock(log()).sent, entry.clone());
                let (n, id2) = (self.clone(), id.clone());
                let run = async move {
                    let r = n.files_send(&id2, &path, &fname, meta.len()).await;
                    let mut e = entry;
                    match &r {
                        Ok(v) => {
                            e["state"] = json!("sent");
                            e["saved"] = v["saved"].clone();
                        }
                        Err(why) => {
                            e["state"] = json!("failed");
                            e["error"] = json!(why);
                        }
                    }
                    e["done"] = json!(crate::now_ms());
                    eprintln!("hearth-link: files: {} to {}: {}", e["name"].as_str().unwrap_or(""), e["to"].as_str().unwrap_or(""), e["state"].as_str().unwrap_or(""));
                    keep(&mut crate::lock(log()).sent, e.clone());
                    e
                };
                if a["wait"] == true {
                    let e = run.await;
                    if e["state"] == "failed" {
                        return Err(e["error"].as_str().unwrap_or("It couldn't be sent").to_string());
                    }
                    return Ok(e);
                }
                tokio::spawn(run);
                Ok(json!({"id": job, "to": name, "state": "sending"}))
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }

    /// Sends one file to `id` (one of your own devices) and waits for its answer.
    async fn files_send(self: &Arc<Self>, id: &str, path: &Path, name: &str, size: u64) -> Result<Value, String> {
        let p2 = path.to_path_buf();
        let hash = tokio::task::spawn_blocking(move || hash_file(&p2)).await.map_err(|e| e.to_string())??;
        let who = crate::lock(&self.peers).get(id).map(|p| p.name.clone()).unwrap_or_else(|| "that device".into());
        let conn = self.connect(id).await?;
        let (mut s, mut r) = conn.open_bi().await.map_err(|e| format!("Can't reach {who}: {e}"))?;
        wire::write_msg(&mut s, &json!({"op": "files.put", "name": name, "size": size, "hash": hash})).await.map_err(|e| format!("Can't reach {who}: {e}"))?;
        // Turned away before a byte is sent (receiving off, no room): said at once.
        let mut f = tokio::fs::File::open(path).await.map_err(|e| format!("{}: {e}", path.display()))?;
        let mut left = size;
        let mut buf = vec![0u8; PIECE];
        use tokio::io::AsyncReadExt;
        while left > 0 {
            let want = (left as usize).min(PIECE);
            let n = f.read(&mut buf[..want]).await.map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("The file got shorter while it was being sent: try again".into());
            }
            if let Err(e) = s.write_all(&buf[..n]).await {
                // The other side may have answered why it stopped.
                if let Ok(Ok(v)) = tokio::time::timeout(Duration::from_secs(3), wire::read_msg(&mut r)).await {
                    if let Some(why) = v["error"].as_str() {
                        return Err(why.to_string());
                    }
                }
                return Err(format!("{who} stopped answering while it was sent ({e}): try again"));
            }
            self.sent_bytes.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
            left -= n as u64;
        }
        let _ = s.finish();
        let v = tokio::time::timeout(Duration::from_secs(120), wire::read_msg(&mut r)).await.map_err(|_| format!("{who} didn't say it got it: try again"))??;
        if let Some(e) = v["error"].as_str() {
            return Err(e.to_string());
        }
        Ok(v)
    }

    /// files.put from one of your own devices (family.rs let nothing else through): the file into Downloads › Hearth
    /// Link, checked, then the answer.
    pub(crate) async fn files_receive(self: &Arc<Self>, peer: &str, req: &Value, s: &mut iroh::endpoint::SendStream, r: &mut iroh::endpoint::RecvStream) {
        let out = self.files_take(peer, req, r).await;
        let reply = match out {
            Ok(v) => v,
            Err(e) => json!({"error": e}),
        };
        let _ = wire::write_msg(s, &reply).await;
        let _ = s.finish();
        let _ = tokio::time::timeout(Duration::from_secs(30), s.stopped()).await;
    }

    async fn files_take(self: &Arc<Self>, peer: &str, req: &Value, r: &mut iroh::endpoint::RecvStream) -> Result<Value, String> {
        let from = {
            let ps = crate::lock(&self.peers);
            match ps.get(peer) {
                Some(p) if p.mine() => p.name.clone(),
                _ => return Err("Files go only between your own devices".into()),
            }
        };
        let me = self.name();
        if !crate::lock(&self.cfg).files_receive {
            return Err(format!("{me} doesn't take files right now: on {me}, turn on Settings › Hearth network › Receive files from my devices"));
        }
        let name = req["name"].as_str().and_then(clean_name).ok_or("That file's name can't be kept")?;
        let size = req["size"].as_u64().ok_or("No size")?;
        let hash = req["hash"].as_str().filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())).ok_or("No hash")?.to_lowercase();
        if size > MAX_FILE {
            return Err(format!("That file is too big ({}): files up to {} go this way", size_words(size), size_words(MAX_FILE)));
        }
        let dir = inbox(&self.home);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{me} couldn't make {}: {e}", dir.display()))?;
        if let Some(free) = crate::free_space(&dir) {
            if free < size.saturating_add(SPARE) {
                return Err(format!("{me} hasn't room for it ({} free, {} needed)", size_words(free), size_words(size)));
            }
        }
        if crate::lock(&self.cfg).files_ask {
            let (from, name) = (from.clone(), name.clone());
            if !tokio::task::spawn_blocking(move || may_it_come(&from, &name, size)).await.unwrap_or(false) {
                return Err(format!("{me} didn't take it: nobody there said yes"));
            }
        }
        let part = dir.join(format!(".{}.{}.hearth-part", name, crate::hex(&crate::random_bytes::<4>())));
        let got = async {
            use tokio::io::AsyncWriteExt;
            let mut f = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
            let mut h = blake3::Hasher::new();
            let mut left = size;
            let mut buf = vec![0u8; PIECE];
            while left > 0 {
                let want = (left as usize).min(PIECE);
                r.read_exact(&mut buf[..want]).await.map_err(|e| format!("it stopped coming halfway ({e})"))?;
                h.update(&buf[..want]);
                f.write_all(&buf[..want]).await.map_err(|e| e.to_string())?;
                left -= want as u64;
            }
            f.sync_all().await.map_err(|e| e.to_string())?;
            if h.finalize().to_hex().as_str() != hash {
                return Err("it arrived changed (its check didn't match)".to_string());
            }
            Ok::<_, String>(())
        }
        .await;
        if let Err(e) = got {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{me} didn't keep it: {e}. Try again"));
        }
        let fin = free_name(&dir, &name);
        if let Err(e) = std::fs::rename(&part, &fin) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{me} couldn't keep it: {e}"));
        }
        let saved = fin.file_name().and_then(|n| n.to_str()).unwrap_or(&name).to_string();
        eprintln!("hearth-link: files: got {saved} ({}) from {from}", size_words(size));
        keep(&mut crate::lock(log()).got, json!({"id": crate::hex(&crate::random_bytes::<6>()), "from": from, "peer": peer, "name": saved, "bytes": size, "at": crate::now_ms()}));
        notify(format!("From {from}: {saved}"), format!("{} · in Downloads › {FOLDER}", size_words(size)));
        Ok(json!({"saved": saved, "bytes": size}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_only_after_a_yes() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("hearth-link-ask-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (says, comes) in [("yes", true), ("no", false), ("", false)] {
            let p = d.join("ask");
            std::fs::write(&p, format!("#!/bin/sh\necho {says}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            // (only this test reads it)
            std::env::set_var("HEARTH_LINK_ASK", &p);
            assert_eq!(may_it_come("Kit", "a.txt", 5), comes, "{says}");
        }
        std::env::set_var("HEARTH_LINK_ASK", d.join("not-there"));
        assert!(!may_it_come("Kit", "a.txt", 5), "nothing here can ask");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_name_never_names_a_folder_a_hidden_file_or_nothing() {
        assert_eq!(clean_name("photo.jpg").as_deref(), Some("photo.jpg"));
        assert_eq!(clean_name("../../etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(clean_name("C:\\Users\\chris\\notes.txt").as_deref(), Some("notes.txt"));
        assert_eq!(clean_name(".bashrc").as_deref(), Some("bashrc"));
        assert_eq!(clean_name("bad\u{7}\nname.txt").as_deref(), Some("badname.txt"));
        for bad in ["", ".", "..", "/", "a/", "  ", "..."] {
            assert_eq!(clean_name(bad), None, "{bad:?}");
        }
        let long = "é".repeat(300);
        let c = clean_name(&long).unwrap();
        assert!(c.len() <= 200 && c.chars().all(|x| x == 'é'));
    }

    #[test]
    fn a_name_thats_taken_gets_a_number_and_nothing_is_written_over() {
        let d = std::env::temp_dir().join(format!("hl-files-{}", crate::hex(&crate::random_bytes::<4>())));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(free_name(&d, "a.txt"), d.join("a.txt"));
        std::fs::write(d.join("a.txt"), b"1").unwrap();
        assert_eq!(free_name(&d, "a.txt"), d.join("a (2).txt"));
        std::fs::write(d.join("a (2).txt"), b"2").unwrap();
        assert_eq!(free_name(&d, "a.txt"), d.join("a (3).txt"));
        std::fs::write(d.join("README"), b"x").unwrap();
        assert_eq!(free_name(&d, "README"), d.join("README (2)"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sizes_in_plain_words_and_the_hash_is_blake3() {
        assert_eq!(size_words(10), "1 KB");
        assert_eq!(size_words(12_345), "13 KB");
        assert_eq!(size_words(3_400_000), "3.4 MB");
        assert_eq!(size_words(MAX_FILE), "68.7 GB");
        let f = std::env::temp_dir().join(format!("hl-hash-{}", crate::hex(&crate::random_bytes::<4>())));
        std::fs::write(&f, b"Hearth").unwrap();
        assert_eq!(hash_file(&f).unwrap(), blake3::hash(b"Hearth").to_hex().to_string());
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn received_files_go_to_downloads_hearth_link() {
        std::env::remove_var("HEARTH_LINK_INBOX");
        assert_eq!(inbox(Path::new("/home/chris")), PathBuf::from("/home/chris/Downloads/Hearth Link"));
    }
}
