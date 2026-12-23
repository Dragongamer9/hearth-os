//! org.freedesktop.RealtimeKit1: lets a program's sound threads go before everything else (PipeWire and games ask), so
//! sound doesn't crackle when the PC is busy. Only a thread of the program that asks, never above the kernel's own, and
//! only while it stays short: the kernel stops a thread that runs longer than RTTIME without a rest.

use crate::auth;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use zbus::message::Header;
use zbus::{fdo, interface, Connection};

const MAX_PRIORITY: i32 = 20;
const MIN_NICE: i32 = -15;
const RTTIME_USEC: i64 = 200_000;
const RESET_ON_FORK: i32 = 0x4000_0000;

#[derive(Default)]
pub struct RealtimeKit {
    /// Per person: when they asked lately (25 in 20 seconds at most, as rtkit does).
    asked: Mutex<HashMap<u32, Vec<Instant>>>,
}

fn status_uid(pid: u32) -> Option<u32> {
    let t = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    t.lines().find_map(|l| l.strip_prefix("Uid:"))?.split_whitespace().nth(1)?.parse().ok()
}

/// "Max realtime timeout  200000  200000  us" -> the hard limit (None: unlimited or not said).
pub fn rttime(limits: &str) -> Option<i64> {
    limits.lines().find_map(|l| l.strip_prefix("Max realtime timeout"))?.split_whitespace().nth(1)?.parse().ok()
}

impl RealtimeKit {
    async fn allowed(&self, conn: &Connection, hdr: &Header<'_>, pid: Option<u64>, tid: u64) -> fdo::Result<i32> {
        let uid = auth::sender_uid(conn, hdr).await?;
        let pid = match pid {
            Some(p) => u32::try_from(p).map_err(|_| fdo::Error::InvalidArgs("no such program".into()))?,
            None => auth::sender_pid(conn, hdr).await?,
        };
        let denied = |t: &str| Err(fdo::Error::AccessDenied(t.into()));
        if status_uid(pid) != Some(uid) && uid != 0 {
            return denied("that program isn't yours");
        }
        if !std::path::Path::new(&format!("/proc/{pid}/task/{tid}")).exists() {
            return denied("that thread isn't the program's");
        }
        let mut a = self.asked.lock().unwrap_or_else(|e| e.into_inner());
        let v = a.entry(uid).or_default();
        v.retain(|t| t.elapsed() < Duration::from_secs(20));
        if v.len() >= 25 {
            return denied("too many threads asked at once");
        }
        v.push(Instant::now());
        i32::try_from(tid).map_err(|_| fdo::Error::InvalidArgs("no such thread".into()))
    }

    fn realtime(tid: i32, pid_limits: &str, priority: u32) -> fdo::Result<()> {
        if priority < 1 || priority as i32 > MAX_PRIORITY {
            return Err(fdo::Error::AccessDenied(format!("a priority from 1 to {MAX_PRIORITY}")));
        }
        if !rttime(pid_limits).is_some_and(|l| l <= RTTIME_USEC) {
            return Err(fdo::Error::AccessDenied("the program has to limit its own realtime run first (RLIMIT_RTTIME)".into()));
        }
        let p = [priority as libc::c_int]; // the kernel's struct sched_param: one number
        // What it starts doesn't inherit it.
        if unsafe { libc::syscall(libc::SYS_sched_setscheduler, tid, libc::SCHED_RR | RESET_ON_FORK, p.as_ptr()) } != 0 {
            return Err(fdo::Error::Failed(std::io::Error::last_os_error().to_string()));
        }
        Ok(())
    }

    fn nice(tid: i32, priority: i32) -> fdo::Result<()> {
        if priority < MIN_NICE {
            return Err(fdo::Error::AccessDenied(format!("no higher than {MIN_NICE}")));
        }
        let p = [0 as libc::c_int];
        unsafe {
            if libc::syscall(libc::SYS_sched_setscheduler, tid, libc::SCHED_OTHER | RESET_ON_FORK, p.as_ptr()) != 0 || libc::setpriority(libc::PRIO_PROCESS, tid as _, priority) != 0 {
                return Err(fdo::Error::Failed(std::io::Error::last_os_error().to_string()));
            }
        }
        Ok(())
    }
}

fn limits_of(tid: i32) -> String {
    std::fs::read_to_string(format!("/proc/{tid}/limits")).unwrap_or_default()
}

#[interface(name = "org.freedesktop.RealtimeKit1")]
impl RealtimeKit {
    async fn make_thread_realtime(&self, thread: u64, priority: u32, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let tid = self.allowed(conn, &hdr, None, thread).await?;
        Self::realtime(tid, &limits_of(tid), priority)
    }
    #[zbus(name = "MakeThreadRealtimeWithPID")]
    async fn make_thread_realtime_with_pid(&self, process: u64, thread: u64, priority: u32, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        let tid = self.allowed(conn, &hdr, Some(process), thread).await?;
        Self::realtime(tid, &limits_of(tid), priority)
    }
    async fn make_thread_high_priority(&self, thread: u64, priority: i32, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        Self::nice(self.allowed(conn, &hdr, None, thread).await?, priority)
    }
    #[zbus(name = "MakeThreadHighPriorityWithPID")]
    async fn make_thread_high_priority_with_pid(&self, process: u64, thread: u64, priority: i32, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        Self::nice(self.allowed(conn, &hdr, Some(process), thread).await?, priority)
    }
    #[zbus(property)]
    fn max_realtime_priority(&self) -> i32 {
        MAX_PRIORITY
    }
    #[zbus(property)]
    fn min_nice_level(&self) -> i32 {
        MIN_NICE
    }
    #[zbus(property, name = "RTTimeUSecMax")]
    fn rttime_usec_max(&self) -> i64 {
        RTTIME_USEC
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_programs_own_limit() {
        let t = "Limit                     Soft Limit           Hard Limit           Units\nMax realtime priority     0                    0\nMax realtime timeout      200000               200000               us\n";
        assert_eq!(super::rttime(t), Some(200_000));
        assert_eq!(super::rttime("Max realtime timeout      unlimited            unlimited            us\n"), None);
    }
}
