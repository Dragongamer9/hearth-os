//! <runtime dir>/hearth/pad.sock: a program says "my window reads the controller itself", a line of JSON each:
//! {"claim": "<app id>"} (held while the connection stays open), {"release": "<app id>"}, {"status": true}; every line gets
//! one back. This person's programs only (folder 0700, socket 0600, and who's asking is checked).

use super::{logic::Pad, note, owners::private_dir};
use crate::common::{json::dumps, value};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

const MAX: usize = 8;
struct Client { s: UnixStream, buf: Vec<u8> }
pub struct OwnerLink { srv: UnixListener, cli: Vec<Client> }

/// Who's on the other end.
pub fn peer(s: &UnixStream) -> Option<u32> {
    // SAFETY: a plain struct of the size given.
    unsafe {
        let mut c: libc::ucred = std::mem::zeroed();
        let mut n = std::mem::size_of_val(&c) as libc::socklen_t;
        let r = libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as *mut libc::c_void, &mut n);
        (r == 0).then_some(c.uid)
    }
}

impl OwnerLink {
    pub fn new(path: &Path) -> std::io::Result<OwnerLink> {
        private_dir(path.parent().unwrap_or(Path::new("/")))?;
        match std::fs::remove_file(path) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} }
        // SAFETY: only this program's own file mode, put back at once.
        let old = unsafe { libc::umask(0o177) };
        let srv = UnixListener::bind(path);
        unsafe { libc::umask(old) };
        let srv = srv?;
        srv.set_nonblocking(true)?;
        Ok(OwnerLink { srv, cli: Vec::new() })
    }
    pub fn fds(&self) -> Vec<RawFd> { std::iter::once(self.srv.as_raw_fd()).chain(self.cli.iter().map(|c| c.s.as_raw_fd())).collect() }

    pub fn read(&mut self, fd: RawFd, pad: &mut Pad) {
        if fd == self.srv.as_raw_fd() {
            let Ok((s, _)) = self.srv.accept() else { return };
            // SAFETY: only asks who we are.
            if peer(&s) == Some(unsafe { libc::getuid() }) && self.cli.len() < MAX && s.set_nonblocking(true).is_ok() { self.cli.push(Client { s, buf: Vec::new() }); }
            return;
        }
        let Some(i) = self.cli.iter().position(|c| c.s.as_raw_fd() == fd) else { return };
        if !talk(&mut self.cli[i], fd, pad) {
            self.cli.remove(i);
            if let Some(o) = pad.owners.as_mut() { o.drop_all(&fd.to_string()); }
            pad.set_front(pad.front.clone(), None, None);
        }
    }
}

/// False: it's gone, or it isn't talking sense.
fn talk(c: &mut Client, fd: RawFd, pad: &mut Pad) -> bool {
    let mut b = [0u8; 4096];
    match c.s.read(&mut b) {
        Ok(0) => return false,
        Ok(n) => c.buf.extend_from_slice(&b[..n]),
        Err(e) => return e.kind() == std::io::ErrorKind::WouldBlock,
    }
    if c.buf.len() > 65536 + b.len() { return false; }
    while let Some(i) = c.buf.iter().position(|x| *x == b'\n') {
        let line: Vec<u8> = c.buf.drain(..=i).collect();
        let Some(m) = serde_json::from_slice::<Value>(&line).ok().filter(Value::is_object) else { continue };
        let claim = value::truthy(&m["claim"]);
        if claim || value::truthy(&m["release"]) {
            let (cmd, app) = if claim { ("claim", &m["claim"]) } else { ("release", &m["release"]) };
            pad.command(&json!({"cmd": cmd, "app": app, "who": fd}));
            if claim { note(&format!("controller: {} claimed over the socket", value::repr(&value::text(app).chars().take(80).collect::<String>()))); }
        }
        let said = dumps(&json!({"ok": true, "front": pad.front, "owner": pad.owner, "mouse": pad.owner_mouse})) + "\n";
        if c.s.write_all(said.as_bytes()).is_err() { return false; }
    }
    true
}
