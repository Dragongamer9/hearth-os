//! runuser: root's helpers do something as a person (`runuser -u chris -- notify-send Hello`): check their password when they change
//! it, say something on their desktop, ask their Hearth Link. The one shape Hearth's helpers use of util-linux's program of that
//! name, whose PAM session isn't wanted here. Only root can; it has no rights of its own.

use std::ffi::CString;
use std::os::unix::process::CommandExt;
use std::process::{exit, Command};

/// (who, what), from `-u WHO [--] WHAT...`
fn asked(args: &[String]) -> Option<(&str, &[String])> {
    let [u, who, rest @ ..] = args else { return None };
    let what = if rest.first().is_some_and(|x| x == "--") { &rest[1..] } else { rest };
    ((u == "-u" || u == "--user") && !who.is_empty() && !who.starts_with('-') && what.first().is_some_and(|x| !x.starts_with('-'))).then_some((who, what))
}

fn stop(why: &str, code: i32) -> ! {
    eprintln!("runuser: {why}");
    exit(code)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((who, what)) = asked(&args) else { stop("usage: runuser -u WHO [--] PROGRAM...", 1) };
    let Ok(name) = CString::new(who) else { stop("no such account", 1) };
    unsafe {
        if libc::geteuid() != 0 {
            stop("only root can", 1);
        }
        let pw = libc::getpwnam(name.as_ptr());
        if pw.is_null() {
            stop(&format!("there's no account {who}"), 1);
        }
        let (uid, gid) = ((*pw).pw_uid, (*pw).pw_gid);
        if libc::initgroups(name.as_ptr(), gid) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 || libc::geteuid() != uid {
            stop(&format!("couldn't become {who}"), 1);
        }
    }
    let e = Command::new(&what[0]).args(&what[1..]).exec();
    stop(&format!("{}: {e}", what[0]), if e.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hearths_helpers_ask() {
        let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let a = v("-u chris -- env A=b notify-send -a Hearth");
        assert_eq!(asked(&a), Some(("chris", &a[3..])));
        let a = v("-u chris true");
        assert_eq!(asked(&a), Some(("chris", &a[2..])));
        for bad in ["-u chris", "-u chris --", "-l chris", "-u -- true", "chris true", "-u chris -c true"] {
            assert_eq!(asked(&v(bad)), None, "{bad}");
        }
    }
}
