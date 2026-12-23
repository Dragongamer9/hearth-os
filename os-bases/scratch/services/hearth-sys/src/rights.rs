//! Starts a program as another user with only the rights it needs:
//!   hearth-sys run USER CAP[,CAP...]|none -- PROGRAM ARGS...
//! Everything else is taken away for good (the bounding set, no_new_privs): it can't get more by running something else.
//! USER root with a list keeps user 0 but only those rights (NetworkManager, bluetoothd: they need root's files).

use std::ffi::CString;

const CAPS: &[(&str, u32)] = &[
    ("chown", 0), ("dac_override", 1), ("dac_read_search", 2), ("fowner", 3), ("kill", 5), ("setgid", 6), ("setuid", 7), ("setpcap", 8),
    ("net_bind_service", 10), ("net_broadcast", 11), ("net_admin", 12), ("net_raw", 13), ("sys_module", 16), ("sys_chroot", 18), ("sys_ptrace", 19),
    ("sys_admin", 21), ("sys_nice", 23), ("sys_resource", 24), ("sys_time", 25), ("sys_tty_config", 26), ("mknod", 27), ("audit_write", 29), ("wake_alarm", 35), ("bpf", 39),
];

#[derive(Debug, PartialEq)]
pub struct Plan {
    user: String,
    caps: u64,
    program: Vec<String>,
}

pub fn parse(args: &[String]) -> Result<Plan, String> {
    let split = args.iter().position(|a| a == "--").ok_or("say -- before the program")?;
    let (head, program) = (&args[..split], args[split + 1..].to_vec());
    let [user, caps] = head else { return Err("hearth-sys run USER CAPS -- PROGRAM".into()) };
    if program.is_empty() {
        return Err("no program to run".into());
    }
    let mut bits = 0u64;
    for c in caps.split(',').filter(|c| *c != "none") {
        let n = CAPS.iter().find(|(n, _)| *n == c).ok_or(format!("{c} isn't a right I know"))?.1;
        bits |= 1 << n;
    }
    Ok(Plan { user: user.clone(), caps: bits, program })
}

/// (uid, gid, every group the user is in)
fn ids(user: &str, passwd: &str, group: &str) -> Option<(u32, u32, Vec<u32>)> {
    let l: Vec<&str> = passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.first() == Some(&user))?;
    let (uid, gid) = (l.get(2)?.parse().ok()?, l.get(3)?.parse().ok()?);
    let mut all = vec![gid];
    for g in group.lines() {
        let f: Vec<&str> = g.split(':').collect();
        if f.get(3).is_some_and(|m| m.split(',').any(|x| x == user)) {
            all.extend(f.get(2).and_then(|n| n.parse::<u32>().ok()));
        }
    }
    all.dedup();
    Some((uid, gid, all))
}

#[repr(C)]
struct CapHeader {
    version: u32,
    pid: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct CapData {
    effective: u32,
    permitted: u32,
    inheritable: u32,
}

pub fn run(args: &[String]) -> Result<(), String> {
    let plan = parse(args)?;
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let (uid, gid, groups) = ids(&plan.user, &read("/etc/passwd"), &read("/etc/group")).ok_or(format!("there's no user {}", plan.user))?;
    let last = |what: &str| format!("{what}: {}", std::io::Error::last_os_error());
    let (lo, hi) = (plan.caps as u32, (plan.caps >> 32) as u32);
    unsafe {
        // The most it can ever have: the kernel says EINVAL past the last right it knows.
        for n in 0..64u32 {
            if plan.caps & (1 << n) == 0 && libc::prctl(libc::PR_CAPBSET_DROP, n as libc::c_ulong, 0, 0, 0) != 0 {
                if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL) {
                    break;
                }
                return Err(last("couldn't take rights away"));
            }
        }
        if uid != 0 {
            libc::prctl(libc::PR_SET_KEEPCAPS, 1, 0, 0, 0);
            if libc::setgroups(groups.len(), groups.as_ptr()) != 0 || libc::setresgid(gid, gid, gid) != 0 || libc::setresuid(uid, uid, uid) != 0 {
                return Err(last("couldn't become that user"));
            }
        }
        let hdr = CapHeader { version: 0x2008_0522, pid: 0 };
        let data = [CapData { effective: lo, permitted: lo, inheritable: lo }, CapData { effective: hi, permitted: hi, inheritable: hi }];
        if libc::syscall(libc::SYS_capset, &hdr, data.as_ptr()) != 0 {
            return Err(last("couldn't set its rights"));
        }
        if uid != 0 {
            for (_, n) in CAPS.iter().filter(|(_, n)| plan.caps & (1 << n) != 0) {
                if libc::prctl(libc::PR_CAP_AMBIENT, libc::PR_CAP_AMBIENT_RAISE, *n as libc::c_ulong, 0, 0) != 0 {
                    return Err(last("couldn't hand its rights on"));
                }
            }
        }
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(last("no_new_privs"));
        }
        // It ends with hearth-sys's own parent (hearth-init), not on its own.
        libc::umask(0o022);
    }
    let argv: Vec<CString> = plan.program.iter().filter_map(|a| CString::new(a.as_str()).ok()).collect();
    let mut ptrs: Vec<*const libc::c_char> = argv.iter().map(|a| a.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    unsafe { libc::execvp(ptrs[0], ptrs.as_ptr()) };
    Err(last(&format!("couldn't start {}", plan.program[0])))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn rights_are_named() {
        let p = parse(&v("ntp sys_time,net_bind_service -- /bin/ntp-daemon --config x")).unwrap();
        assert_eq!(p.caps, (1 << 25) | (1 << 10));
        assert_eq!(p.program, v("/bin/ntp-daemon --config x"));
        assert_eq!(parse(&v("nobody none -- /bin/true")).unwrap().caps, 0);
        assert!(parse(&v("ntp everything -- /bin/true")).is_err(), "an unknown right is refused, not skipped");
        assert!(parse(&v("ntp none /bin/true")).is_err());
    }

    #[test]
    fn a_users_groups() {
        let (u, g, all) = ids("ntp", "root:x:0:0::/:/bin/sh\nntp:x:87:87::/:/bin/false\n", "ntp:x:87:\nextra:x:9:a,ntp\nno:x:5:ntpx\n").unwrap();
        assert_eq!((u, g, all), (87, 87, vec![87, 9]));
        assert!(ids("gone", "", "").is_none());
    }
}
