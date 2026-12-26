//! The closed box: where a package's makers' own programs and scripts run, and only there. Its root is a small system in a folder; who's
//! "root" in it is nobody on the PC (numbers from BASE on); it has its own processes, folders and host name, and no internet unless said.
//! Hearth's folders, devices and programs aren't in it.

use std::ffi::CString;
use std::io::{self, Read, Write};
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Who the box's own root (0) is on the PC: a number nobody has.
pub const BASE: u32 = 1_000_000;
const MANY: u32 = 65_536;

pub struct Box_<'a> {
    /// The folders its root is made of, the lowest first.
    pub layers: Vec<PathBuf>,
    /// What's changed goes here (beside it, a folder NAME.work is used).
    pub upper: PathBuf,
    pub net: bool,
    /// (on the PC, in the box): shared folders of Hearth's own making.
    pub binds: Vec<(PathBuf, &'a str)>,
    pub env: Vec<(&'a str, &'a str)>,
}

fn ok(r: libc::c_int) -> io::Result<()> {
    if r == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn c(s: impl AsRef<std::ffi::OsStr>) -> CString {
    CString::new(s.as_ref().as_encoded_bytes()).unwrap_or_default()
}

fn mount(src: &str, to: &Path, kind: &str, flags: libc::c_ulong, opts: &str) -> io::Result<()> {
    let (s, t, k, o) = (c(src), c(to), c(kind), c(opts));
    ok(unsafe { libc::mount(s.as_ptr(), t.as_ptr(), k.as_ptr(), flags, o.as_ptr().cast()) }).map_err(|e| io::Error::new(e.kind(), format!("{src} at {}: {e}", to.display())))
}

/// Runs `f` as the box's root, in another process, with what it says read back. (its code, what it said)
fn as_nobody(most: Duration, f: impl FnOnce() -> io::Result<i32>) -> io::Result<(i32, String)> {
    let (mut go, mut said) = ([0; 2], [0; 2]);
    ok(unsafe { libc::pipe2(go.as_mut_ptr(), libc::O_CLOEXEC) })?;
    ok(unsafe { libc::pipe2(said.as_mut_ptr(), libc::O_CLOEXEC) })?;
    let mut ready = [0; 2];
    ok(unsafe { libc::pipe2(ready.as_mut_ptr(), libc::O_CLOEXEC) })?;
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        return Err(io::Error::last_os_error());
    }
    if pid == 0 {
        let r = (|| {
            unsafe {
                libc::setsid();
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                libc::close(go[1]);
                libc::dup2(said[1], 1);
                libc::dup2(said[1], 2);
                let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY);
                libc::dup2(null, 0);
            }
            ok(unsafe { libc::unshare(libc::CLONE_NEWUSER) })?;
            unsafe { libc::write(ready[1], b"x".as_ptr().cast(), 1) };
            let mut b = [0u8; 1];
            if unsafe { libc::read(go[0], b.as_mut_ptr().cast(), 1) } != 1 {
                return Err(io::Error::other("the box couldn't be made"));
            }
            unsafe {
                libc::setgroups(0, std::ptr::null());
                libc::setresgid(0, 0, 0);
                libc::setresuid(0, 0, 0);
                libc::umask(0o022);
            }
            f()
        })();
        let code = match r {
            Ok(n) => n,
            Err(e) => {
                println!("the box: {e}");
                125
            }
        };
        let _ = io::stdout().flush();
        unsafe { libc::_exit(code) };
    }
    unsafe {
        libc::close(go[0]);
        libc::close(said[1]);
        libc::close(ready[1]);
        let mut b = [0u8; 1];
        libc::read(ready[0], b.as_mut_ptr().cast(), 1);
        libc::close(ready[0]);
    }
    let map = format!("0 {BASE} {MANY}\n");
    let maps = std::fs::write(format!("/proc/{pid}/uid_map"), &map).and_then(|()| std::fs::write(format!("/proc/{pid}/gid_map"), &map));
    let mut go = unsafe { std::fs::File::from_raw_fd(go[1]) };
    if maps.is_ok() {
        let _ = go.write_all(b"x");
    }
    drop(go);
    let mut said = unsafe { std::fs::File::from_raw_fd(said[0]) };
    let read = std::thread::spawn(move || {
        let mut t = Vec::new();
        let _ = said.read_to_end(&mut t);
        String::from_utf8_lossy(&t).into_owned()
    });
    let (begun, mut status) = (Instant::now(), 0);
    loop {
        match unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } {
            0 if begun.elapsed() > most => unsafe {
                libc::kill(-pid, libc::SIGKILL);
                libc::kill(pid, libc::SIGKILL);
            },
            0 => {}
            _ => break,
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = read.join().unwrap_or_default();
    maps?;
    Ok((if libc::WIFEXITED(status) { libc::WEXITSTATUS(status) } else { 124 }, text))
}

/// Folders and files made as the box's root (its own, on the PC nobody's).
pub fn make(f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    match as_nobody(Duration::from_secs(1800), || f().map(|()| 0))? {
        (0, _) => Ok(()),
        (_, t) => Err(io::Error::other(t.trim().to_string())),
    }
}

impl Box_<'_> {
    /// Runs a command in it. (its code, all it said)
    pub fn run(&self, cmd: &[&str], most: Duration) -> io::Result<(i32, String)> {
        let work = PathBuf::from(format!("{}.work", self.upper.display()));
        let (upper, w) = (self.upper.clone(), work.clone());
        make(move || std::fs::create_dir_all(&upper).and_then(|()| std::fs::create_dir_all(&w)))?;
        as_nobody(most, || {
            ok(unsafe { libc::unshare(libc::CLONE_NEWNS | libc::CLONE_NEWPID | libc::CLONE_NEWIPC | libc::CLONE_NEWUTS | if self.net { 0 } else { libc::CLONE_NEWNET }) })?;
            let pid = unsafe { libc::fork() };
            if pid != 0 {
                let mut st = 0;
                unsafe { libc::waitpid(pid, &mut st, 0) };
                return Ok(if libc::WIFEXITED(st) { libc::WEXITSTATUS(st) } else { 124 });
            }
            unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) };
            self.inside(&work, cmd)?;
            Err(io::Error::other(format!("{} didn't start: {}", cmd[0], io::Error::last_os_error())))
        })
    }

    fn inside(&self, work: &Path, cmd: &[&str]) -> io::Result<()> {
        mount("none", Path::new("/"), "", libc::MS_REC | libc::MS_PRIVATE, "")?;
        let m = Path::new("/tmp");
        let lower: Vec<String> = self.layers.iter().rev().map(|p| p.display().to_string()).collect();
        std::fs::create_dir_all(work.join("w"))?;
        mount("overlay", m, "overlay", libc::MS_NODEV, &format!("userxattr,lowerdir={},upperdir={},workdir={}", lower.join(":"), self.upper.display(), work.join("w").display()))?;
        for d in ["proc", "dev", "tmp", "run", "sys", "etc"] {
            let _ = std::fs::create_dir(m.join(d));
        }
        mount("tmpfs", &m.join("dev"), "tmpfs", libc::MS_NOSUID, "mode=755,size=8m")?;
        for d in ["null", "zero", "full", "random", "urandom", "tty"] {
            std::fs::write(m.join("dev").join(d), "")?;
            mount(&format!("/dev/{d}"), &m.join("dev").join(d), "", libc::MS_BIND, "")?;
        }
        for (l, t) in [("fd", "/proc/self/fd"), ("stdin", "/proc/self/fd/0"), ("stdout", "/proc/self/fd/1"), ("stderr", "/proc/self/fd/2")] {
            std::os::unix::fs::symlink(t, m.join("dev").join(l))?;
        }
        std::fs::create_dir(m.join("dev/shm"))?;
        std::fs::create_dir(m.join("dev/pts"))?;
        mount("devpts", &m.join("dev/pts"), "devpts", libc::MS_NOSUID | libc::MS_NOEXEC, "newinstance,ptmxmode=0666,mode=620")?;
        std::os::unix::fs::symlink("pts/ptmx", m.join("dev/ptmx"))?;
        if self.net {
            let _ = std::fs::remove_file(m.join("etc/resolv.conf"));
            std::fs::write(m.join("etc/resolv.conf"), std::fs::read("/etc/resolv.conf")?)?;
        }
        for (from, to) in &self.binds {
            let to = m.join(to.trim_start_matches('/'));
            std::fs::create_dir_all(&to)?;
            mount(&from.to_string_lossy(), &to, "", libc::MS_BIND, "")?;
        }
        mount("proc", &m.join("proc"), "proc", libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOEXEC, "")?;
        mount("tmpfs", &m.join("run"), "tmpfs", libc::MS_NOSUID | libc::MS_NODEV, "mode=755")?;
        mount("tmpfs", &m.join("tmp"), "tmpfs", libc::MS_NOSUID | libc::MS_NODEV, "mode=1777")?;
        std::env::set_current_dir(m)?;
        let dot = c(".");
        if unsafe { libc::syscall(libc::SYS_pivot_root, dot.as_ptr(), dot.as_ptr()) } == 0 {
            ok(unsafe { libc::umount2(dot.as_ptr(), libc::MNT_DETACH) })?;
        } else {
            // (a system that runs from memory has no root to put aside: moved over it instead)
            mount(".", Path::new("/"), "", libc::MS_MOVE, "")?;
            ok(unsafe { libc::chroot(dot.as_ptr()) })?;
        }
        std::env::set_current_dir("/")?;
        let name = c("closed-box");
        unsafe {
            libc::sethostname(name.as_ptr(), 10);
            // (nothing that's opened in the box can get more rights on the PC than nobody has)
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
        }
        use std::os::unix::process::CommandExt;
        let e = std::process::Command::new(cmd[0])
            .args(&cmd[1..])
            .env_clear()
            .env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin")
            .env("HOME", "/root")
            .env("LC_ALL", "C.UTF-8")
            .envs(self.env.iter().copied())
            .exec();
        Err(io::Error::other(format!("{}: {e}", cmd[0])))
    }
}
