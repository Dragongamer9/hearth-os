//! Starts a service only when somebody needs it: `hearth-sys wait-for SOCKET [--jobs FOLDER] -- PROGRAM...` holds the
//! service's socket itself, starts the program with it the moment somebody talks to it (the way CUPS takes a socket from who
//! started it: UPSTART_EVENTS and UPSTART_FDS), and when the program ends because there was nothing to do, waits again. The
//! socket is there all along, so nobody is turned away in between. --jobs: also at start when there's work left in FOLDER.

use std::os::fd::{AsRawFd, IntoRawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::process::Command;
use std::time::{Duration, Instant};

fn left(folder: &str) -> bool {
    std::fs::read_dir(folder).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with('d')))
}

pub fn wait_for(args: &[String]) -> Result<(), String> {
    let split = args.iter().position(|a| a == "--").ok_or("wait-for SOCKET [--jobs FOLDER] -- PROGRAM...")?;
    let (head, program) = (&args[..split], &args[split + 1..]);
    let (path, jobs) = match head {
        [p] => (p, None),
        [p, j, f] if j == "--jobs" => (p, Some(f)),
        _ => return Err("wait-for SOCKET [--jobs FOLDER] -- PROGRAM...".into()),
    };
    let first = program.first().ok_or("no program")?;
    if let Some(d) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755));
    }
    let _ = std::fs::remove_file(path);
    let l = UnixListener::bind(path).map_err(|e| format!("{path}: {e}"))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o666)).map_err(|e| e.to_string())?;
    let mut at_once = jobs.is_some_and(|j| left(j));
    let mut wait = Duration::from_secs(1);
    loop {
        if !at_once {
            let mut p = libc::pollfd { fd: l.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut p, 1, -1) } < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                return Err(std::io::Error::last_os_error().to_string());
            }
            if p.revents & libc::POLLIN == 0 {
                continue;
            }
        }
        at_once = false;
        // A copy of the socket for the program (this one closes by itself in it).
        let fd = l.try_clone().map_err(|e| e.to_string())?.into_raw_fd();
        unsafe { libc::fcntl(fd, libc::F_SETFD, 0) };
        let begun = Instant::now();
        let mut child = Command::new(first).args(&program[1..]).env("UPSTART_EVENTS", "socket").env("UPSTART_FDS", fd.to_string()).spawn().map_err(|e| format!("{first}: {e}"))?;
        unsafe { libc::close(fd) };
        println!("{first} started: somebody asked for it");
        let s = child.wait().map_err(|e| e.to_string())?;
        println!("{first} ended ({s}) after {} s", begun.elapsed().as_secs());
        // One that can't stay up isn't started again and again: longer waits, up to a minute.
        if !s.success() && begun.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(wait);
            wait = (wait * 2).min(Duration::from_secs(60));
        } else {
            wait = Duration::from_secs(1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_real_jobs_count() {
        let d = std::env::temp_dir().join(format!("hearth-jobs-{}", std::process::id()));
        std::fs::create_dir_all(d.join("tmp")).unwrap();
        assert!(!super::left(&d.to_string_lossy()));
        std::fs::write(d.join("d00001-001"), "x").unwrap();
        assert!(super::left(&d.to_string_lossy()));
        std::fs::remove_dir_all(d).unwrap();
        assert!(!super::left("/nowhere"));
    }
}
