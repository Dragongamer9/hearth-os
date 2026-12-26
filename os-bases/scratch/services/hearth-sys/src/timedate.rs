//! org.freedesktop.timedate1: the time zone, the clock, and keeping it right from the internet (ntp-daemon, ntpd-rs, run
//! as its own user with only the right to set the clock). The time zone is where the link
//! /etc/localtime leads; automatic time on or off is /var/lib/hearth/system/time.json.
//!
//! From the USB stick the PC's own clock (it runs while the PC is off, and Windows reads it) is never written: Windows keeps it hours
//! off from what Hearth would write. ntp-daemon tells the kernel that the time is in step, and the kernel then copies it to that clock every
//! 11 minutes by itself; so it isn't started there. The time is asked for once an hour instead (`from_web`), and only the running clock is
//! set, the old way (settimeofday), after which the kernel counts it as not in step (STA_UNSYNC) and copies nothing.

use crate::{auth, store};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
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
/// From the USB stick: the running clock was set from the internet.
static SET: AtomicBool = AtomicBool::new(false);
static ASKING: AtomicBool = AtomicBool::new(false);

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
    if hearth_init::keep::from_stick() {
        // (asked beside everything else: an answer can take a while)
        d.next = Instant::now() + Duration::from_secs(60);
        if !ASKING.swap(true, Ordering::SeqCst) {
            std::thread::spawn(|| {
                let r = from_web();
                let mut g = DAEMON.lock().unwrap_or_else(|e| e.into_inner());
                // (turned off while it was asked: the clock is the person's)
                if let (Some(d), Some(t)) = (g.as_mut(), r) {
                    match put_clock_right(t) {
                        Ok(()) => {
                            SET.store(true, Ordering::SeqCst);
                            d.next = Instant::now() + Duration::from_secs(3600);
                        }
                        Err(e) => eprintln!("{e}"),
                    }
                }
                ASKING.store(false, Ordering::SeqCst);
            });
        }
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

/// The time by the internet, in seconds, and when it was so. A web server's own "Date", over a connection whose certificate is checked;
/// a plain time server when that doesn't work (a clock so wrong that certificates look out of date), as in ntp.toml.
fn from_web() -> Option<(i64, Instant)> {
    let me = std::env::current_exe().unwrap_or_else(|_| "/bin/hearth-sys".into());
    for url in ["https://www.cloudflare.com/", "https://github.com/"] {
        let asked = Instant::now();
        let Ok(o) = std::process::Command::new(&me).args(["run", "ntp", "none", "--", "/bin/curl", "-q", "-sSI", "-m", "15", url]).stdin(std::process::Stdio::null()).output() else { continue };
        let text = String::from_utf8_lossy(&o.stdout);
        let date = text.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("date")).and_then(|(_, v)| web_date(v.trim()));
        // (an answer that took long says too little about now)
        if let (true, Some(t), true) = (o.status.success(), date, asked.elapsed().as_secs() < 5) {
            return Some((t, Instant::now()));
        }
    }
    time_server("time.nist.gov:123")
}

/// "Sat, 26 Dec 2026 17:03:12 GMT" -> seconds since 1970.
fn web_date(t: &str) -> Option<i64> {
    let f: Vec<&str> = t.split_whitespace().collect();
    let [_, day, month, year, clock, "GMT"] = f[..] else { return None };
    let month = 1 + ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == month)? as i32;
    let c: Vec<i32> = clock.split(':').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [h, m, s] = c[..] else { return None };
    let (day, year): (i32, i32) = (day.parse().ok()?, year.parse().ok()?);
    if !(1..=31).contains(&day) || !(2026..2200).contains(&year) || !(0..24).contains(&h) || !(0..60).contains(&m) || !(0..=60).contains(&s) {
        return None;
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    (tm.tm_sec, tm.tm_min, tm.tm_hour, tm.tm_mday, tm.tm_mon, tm.tm_year) = (s, m, h, day, month - 1, year - 1900);
    Some(unsafe { libc::timegm(&mut tm) })
}

fn time_server(at: &str) -> Option<(i64, Instant)> {
    use std::net::{ToSocketAddrs, UdpSocket};
    let to = at.to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    s.connect(to).ok()?;
    let mut ask = [0u8; 48];
    ask[0] = 0x23; // version 4, a client
    ask[40..48].copy_from_slice(&now_usec().to_be_bytes()); // it has to say this back
    s.send(&ask).ok()?;
    let mut b = [0u8; 48];
    let n = s.recv(&mut b).ok()?;
    (n == 48).then(|| server_time(&ask, &b)).flatten().map(|t| (t, Instant::now()))
}

/// A time server's answer to `ask` -> seconds since 1970.
fn server_time(ask: &[u8; 48], b: &[u8; 48]) -> Option<i64> {
    if b[0] & 7 != 4 || b[0] >> 6 == 3 || !(1..16).contains(&b[1]) || b[24..32] != ask[40..48] {
        return None;
    }
    let t = u32::from_be_bytes([b[40], b[41], b[42], b[43]]) as i64;
    // Counted from 1900, and from 2036 on again.
    Some(t + if t < 1 << 31 { 1 << 32 } else { 0 } - 2_208_988_800).filter(|t| *t > 1_767_225_600)
}

/// The running clock, when it's more than 2 seconds off. It never touches the PC's own.
fn put_clock_right((t, when): (i64, Instant)) -> Result<(), String> {
    let t = t + when.elapsed().as_secs() as i64;
    if (t - (now_usec() / 1_000_000) as i64).abs() <= 2 {
        return Ok(());
    }
    println!("the clock was {} s off: set from the internet (the PC's own is left as it is)", t - (now_usec() / 1_000_000) as i64);
    set_clock(t * 1_000_000)
}

fn set_clock(usec: i64) -> Result<(), String> {
    let tv = libc::timeval { tv_sec: usec / 1_000_000, tv_usec: usec % 1_000_000 };
    if unsafe { libc::settimeofday(&tv, std::ptr::null()) } != 0 {
        return Err(format!("couldn't set the clock: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

/// Has the clock been set from the internet? The kernel keeps how far off it may be: under 16 seconds is what systemd
/// calls synchronized too.
fn synced() -> bool {
    if hearth_init::keep::from_stick() {
        return SET.load(Ordering::SeqCst);
    }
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

/// The PC's own clock (it runs while the PC is off) gets the time too; never from the USB stick.
fn save_rtc() {
    if hearth_init::keep::from_stick() {
        return;
    }
    let secs = (now_usec() / 1_000_000) as _;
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
        set_clock(want).map_err(failed)?;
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
    fn the_time_by_the_internet_is_read_right() {
        assert_eq!(web_date("Sat, 26 Dec 2026 17:03:12 GMT"), Some(1_798_304_592));
        assert_eq!(web_date("Thu, 29 Feb 2028 00:00:00 GMT"), Some(1_835_395_200));
        for bad in ["", "yesterday", "Sat, 26 Dec 2026 17:03:12 CET", "Sat, 26 Foo 2026 17:03:12 GMT", "Sat, 26 Dec 1999 17:03:12 GMT", "Sat, 26 Dec 2026 25:03:12 GMT", "Sat, 26 Dec 2026 17:03 GMT"] {
            assert_eq!(web_date(bad), None, "{bad}");
        }
        let mut ask = [0u8; 48];
        ask[40..48].copy_from_slice(&7u64.to_be_bytes());
        let mut b = [0u8; 48];
        (b[0], b[1]) = (0x24, 1);
        b[24..32].copy_from_slice(&7u64.to_be_bytes());
        b[40..44].copy_from_slice(&((1_798_304_592i64 + 2_208_988_800) as u32).to_be_bytes());
        assert_eq!(server_time(&ask, &b), Some(1_798_304_592));
        // After 2036 the count starts at 0 again.
        let mut later = b;
        later[40..44].copy_from_slice(&((2_100_000_000i64 + 2_208_988_800 - (1 << 32)) as u32).to_be_bytes());
        assert_eq!(server_time(&ask, &later), Some(2_100_000_000));
        // Not an answer to what was asked, from a server that isn't in step, or no time at all.
        for (at, v) in [(31, 8), (0, 0xe4), (1, 0), (0, 0x23)] {
            let mut x = b;
            x[at] = v;
            assert_eq!(server_time(&ask, &x), None, "byte {at}");
        }
    }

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
