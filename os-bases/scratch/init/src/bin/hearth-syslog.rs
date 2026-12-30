//! hearth-syslog: programs' messages to the system's log (/dev/log, what syslog() writes to: PAM, sudo, NetworkManager's
//! helpers) go into /run/log/syslog.log with the time, one line each. The service manager puts big logs aside.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;

#[allow(deprecated)]
fn now() -> String {
    let mut b = [0u8; 32];
    let n = unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        libc::strftime(b.as_mut_ptr() as *mut libc::c_char, 32, c"%Y-%m-%d %H:%M:%S".as_ptr(), &tm)
    };
    String::from_utf8_lossy(&b[..n]).into_owned()
}

/// "<86>Dec 23 06:48:00 sudo[12]: words" without its number and its own time.
fn tidy(m: &str) -> &str {
    let m = m.strip_prefix('<').and_then(|r| r.split_once('>')).map(|x| x.1).unwrap_or(m).trim_end_matches(['\n', '\0']);
    let b = m.as_bytes();
    if b.len() > 16 && b[3] == b' ' && b[6] == b' ' && b[9] == b':' && b[12] == b':' && b[15] == b' ' { &m[16..] } else { m }
}

fn main() {
    let _ = std::fs::remove_file("/dev/log");
    let s = match UnixDatagram::bind("/dev/log") {
        Ok(s) => s,
        Err(e) => {
            println!("couldn't open /dev/log: {e}");
            std::process::exit(1);
        }
    };
    let _ = std::fs::set_permissions("/dev/log", std::fs::Permissions::from_mode(0o666));
    let mut b = vec![0u8; 8192];
    while let Ok(n) = s.recv(&mut b) {
        let t = String::from_utf8_lossy(&b[..n]).replace('\n', " ");
        // (its own output is this service's log)
        println!("{} {}", now(), tidy(&t));
        let _ = std::io::stdout().flush();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_message_without_its_number_and_time() {
        assert_eq!(super::tidy("<86>Dec 23 06:48:00 sudo[12]: hello\n"), "sudo[12]: hello");
        assert_eq!(super::tidy("<6>kernel-like words"), "kernel-like words");
    }
}
