//! org.freedesktop.timedate1: the time zone, the clock, and keeping it right from the internet (ntp-daemon, ntpd-rs, run
//! as its own user with only the right to set the clock). The time zone is a link, /var/lib/hearth/system/localtime,
//! where /etc/localtime leads; automatic time on or off is time.json there.

use crate::{auth, store};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{fdo, interface, Connection};

pub const ZONEINFO: &str = "/usr/share/zoneinfo";
const NTP: &str = "/bin/ntp-daemon";
const DEFAULT_ZONE: &str = "UTC";

struct Daemon {
    child: Option<Child>,
    next: Instant,
    wait: Duration,
}
static DAEMON: Mutex<Option<Daemon>> = Mutex::new(None);

pub fn valid_zone(z: &str) -> bool {
    !z.is_empty()
        && z.len() < 64
        && z.split('/').all(|p| !p.is_empty() && !p.starts_with('.') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b)))
        && std::fs::read(store::at(ZONEINFO).join(z)).is_ok_and(|b| b.starts_with(b"TZif"))
}

pub fn zone() -> String {
    std::fs::read_link(store::file("localtime"))
        .ok()
        .and_then(|l| l.to_string_lossy().split_once("/zoneinfo/").map(|(_, z)| z.to_string()))
        .filter(|z| valid_zone(z))
        .unwrap_or_else(|| DEFAULT_ZONE.into())
}

pub fn set_zone(z: &str) -> Result<(), String> {
    if !valid_zone(z) {
        return Err(format!("Invalid or not installed time zone '{z}'"));
    }
    let link = store::file("localtime");
    std::fs::create_dir_all(store::at(store::DIR)).map_err(|e| e.to_string())?;
    let tmp = link.with_extension("new");
    let _ = std::fs::remove_file(&tmp);
    symlink(Path::new(ZONEINFO).join(z), &tmp).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &link).map_err(|e| e.to_string())
}

/// Every zone people pick from (zone1970.tab misses a few that zone.tab has), and UTC.
pub fn zones() -> Vec<String> {
    let mut v: Vec<String> = vec!["UTC".into()];
    for t in ["zone.tab", "zone1970.tab"] {
        let text = std::fs::read_to_string(store::at(ZONEINFO).join(t)).unwrap_or_default();
        v.extend(text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('\t').nth(2)).map(str::to_string));
    }
    v.sort();
    v.dedup();
    v
}

/// Automatic time: on unless it was turned off. None: the file is there and can't be read (nothing changes then).
fn ntp_wanted() -> Result<bool, String> {
    let good = |t: &str| serde_json::from_str::<serde_json::Value>(t).is_ok_and(|v| v["ntp"].is_boolean());
    let t = store::read_checked(&store::file("time.json"), good)?;
    Ok(t.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["ntp"].as_bool()).unwrap_or(true))
}

pub fn at_start() -> Result<(), String> {
    let on = ntp_wanted();
    if *on.as_ref().unwrap_or(&true) {
        start_daemon();
    }
    on.map(|_| ())
}

fn start_daemon() {
    if Path::new(NTP).exists() {
        let mut d = DAEMON.lock().unwrap_or_else(|e| e.into_inner());
        d.get_or_insert(Daemon { child: None, next: Instant::now(), wait: Duration::from_secs(1) });
    }
    tick();
}

fn stop_daemon() {
    if let Some(mut c) = DAEMON.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|d| d.child) {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// Keeps ntp-daemon running while automatic time is on (waiting longer each time it fails, up to 5 minutes).
pub fn tick() {
    let mut g = DAEMON.lock().unwrap_or_else(|e| e.into_inner());
    let Some(d) = g.as_mut() else { return };
    if let Some(c) = &mut d.child {
        match c.try_wait() {
            Ok(None) => return,
            r => {
                eprintln!("ntp-daemon stopped ({r:?}); starting it again in {} s", d.wait.as_secs());
                d.child = None;
                d.next = Instant::now() + d.wait;
                d.wait = (d.wait * 2).min(Duration::from_secs(300));
            }
        }
    }
    if Instant::now() < d.next {
        return;
    }
    let me = std::env::current_exe().unwrap_or_else(|_| "/bin/hearth-sys".into());
    match std::process::Command::new(me).args(["run", "ntp", "sys_time", "--", NTP, "--config", "/etc/ntpd-rs/ntp.toml"]).stdin(std::process::Stdio::null()).spawn() {
        Ok(c) => d.child = Some(c),
        Err(e) => {
            eprintln!("couldn't start ntp-daemon: {e}");
            d.next = Instant::now() + d.wait;
        }
    }
}

/// Has the clock been set from the internet? The kernel keeps how far off it may be: under 16 seconds is what systemd
/// calls synchronized too.
fn synced() -> bool {
    let mut t: libc::timex = unsafe { std::mem::zeroed() };
    unsafe { libc::adjtimex(&mut t) >= 0 && t.maxerror < 16_000_000 && t.status & libc::STA_UNSYNC == 0 }
}

fn now_usec() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0)
}

/// linux/rtc.h's struct rtc_time, in UTC.
#[repr(C)]
#[derive(Default)]
struct RtcTime {
    v: [libc::c_int; 9],
}
const RTC_RD_TIME: u64 = 0x8024_7009;
const RTC_SET_TIME: u64 = 0x4024_700a;

fn rtc<T>(f: impl FnOnce(i32) -> T) -> Option<T> {
    use std::os::fd::AsRawFd;
    std::fs::File::open("/dev/rtc0").ok().map(|d| f(d.as_raw_fd()))
}

fn rtc_usec() -> u64 {
    let mut t = RtcTime::default();
    if rtc(|fd| unsafe { libc::ioctl(fd, RTC_RD_TIME as _, &mut t) }) != Some(0) {
        return 0;
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    (tm.tm_sec, tm.tm_min, tm.tm_hour, tm.tm_mday, tm.tm_mon, tm.tm_year) = (t.v[0], t.v[1], t.v[2], t.v[3], t.v[4], t.v[5]);
    unsafe { libc::timegm(&mut tm) as u64 * 1_000_000 }
}

/// The PC's own clock (it runs while the PC is off) gets the time too.
fn save_rtc() {
    let secs = (now_usec() / 1_000_000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::gmtime_r(&secs, &mut tm) };
    let t = RtcTime { v: [tm.tm_sec, tm.tm_min, tm.tm_hour, tm.tm_mday, tm.tm_mon, tm.tm_year, 0, 0, 0] };
    if rtc(|fd| unsafe { libc::ioctl(fd, RTC_SET_TIME as _, &t) }) != Some(0) {
        eprintln!("the PC's own clock couldn't be set");
    }
}

fn failed(e: String) -> fdo::Error {
    fdo::Error::Failed(e)
}

pub struct Timedate;

#[interface(name = "org.freedesktop.timedate1")]
impl Timedate {
    #[zbus(property)]
    fn timezone(&self) -> String {
        zone()
    }
    #[zbus(property, name = "LocalRTC")]
    fn local_rtc(&self) -> bool {
        false
    }
    #[zbus(property, name = "CanNTP")]
    fn can_ntp(&self) -> bool {
        Path::new(NTP).exists()
    }
    #[zbus(property, name = "NTP")]
    fn ntp(&self) -> bool {
        DAEMON.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }
    #[zbus(property(emits_changed_signal = "false"), name = "NTPSynchronized")]
    fn ntp_synchronized(&self) -> bool {
        synced()
    }
    #[zbus(property(emits_changed_signal = "false"), name = "TimeUSec")]
    fn time_usec(&self) -> u64 {
        now_usec()
    }
    #[zbus(property(emits_changed_signal = "false"), name = "RTCTimeUSec")]
    fn rtc_time_usec(&self) -> u64 {
        rtc_usec()
    }

    async fn set_time(&self, usec_utc: i64, relative: bool, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        auth::check(conn, &hdr, "org.freedesktop.timedate1.set-time", interactive, false).await?;
        if DAEMON.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            return Err(failed("Automatic time synchronization is enabled (NTP)".into()));
        }
        let want = if relative { now_usec() as i64 + usec_utc } else { usec_utc };
        if want < 0 {
            return Err(fdo::Error::InvalidArgs("a time before 1970".into()));
        }
        let tv = libc::timeval { tv_sec: want / 1_000_000, tv_usec: want % 1_000_000 };
        if unsafe { libc::settimeofday(&tv, std::ptr::null()) } != 0 {
            return Err(failed(format!("couldn't set the clock: {}", std::io::Error::last_os_error())));
        }
        save_rtc();
        Ok(())
    }

    async fn set_timezone(&self, timezone: String, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        auth::check(conn, &hdr, "org.freedesktop.timedate1.set-timezone", interactive, false).await?;
        set_zone(&timezone).map_err(fdo::Error::InvalidArgs)?;
        let _ = self.timezone_changed(&em).await;
        Ok(())
    }

    #[zbus(name = "SetLocalRTC")]
    async fn set_local_rtc(&self, local_rtc: bool, _fix_system: bool, _interactive: bool) -> fdo::Result<()> {
        if local_rtc {
            return Err(fdo::Error::NotSupported("Hearth keeps the PC's own clock in UTC".into()));
        }
        Ok(())
    }

    #[zbus(name = "SetNTP")]
    async fn set_ntp(&self, use_ntp: bool, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        auth::check(conn, &hdr, "org.freedesktop.timedate1.set-ntp", interactive, false).await?;
        if use_ntp && !Path::new(NTP).exists() {
            return Err(fdo::Error::NotSupported("NTP not supported (ntp-daemon isn't on this system)".into()));
        }
        // A person's choice replaces a damaged file: that's the one time it may.
        store::write(&store::file("time.json"), &format!("{{\"ntp\": {use_ntp}}}\n")).map_err(failed)?;
        if use_ntp {
            start_daemon();
        } else {
            stop_daemon();
        }
        let _ = self.n_t_p_changed(&em).await;
        Ok(())
    }

    fn list_timezones(&self) -> Vec<String> {
        zones()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_names_cant_lead_elsewhere() {
        for bad in ["", "../../etc/passwd", "/etc/passwd", "America/../x", "America//Chicago", ".hidden", "A b"] {
            assert!(!valid_zone(bad), "{bad}");
        }
        // The build machine has zone files of its own.
        if Path::new("/usr/share/zoneinfo/America/Chicago").exists() {
            assert!(valid_zone("America/Chicago"));
            assert!(!valid_zone("America/Nowhere"));
            assert!(!valid_zone("zone.tab"), "a file that isn't a zone");
        }
    }
}
