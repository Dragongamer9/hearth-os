//! What this PC says about itself: which folders and drives may be shared (the root helper checks all of it again),
//! snapshots, games, services, Tailscale. And the root helper itself, through pkexec.

use crate::common::py::*;
use crate::common::net;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;

pub const COMES_LATER: &str = "Home server comes with the next Hearth OS update";
pub fn root_helper() -> String { std::env::var("HEARTH_HOME_SERVER_ROOT").unwrap_or_else(|_| "/usr/libexec/nimbus/hearth-home-server-helper".into()) }
/// The root helper's rules can be used (it's on this PC): without it Home server isn't there yet.
pub fn need_helper() -> Res<()> { if exists(&root_helper()) { Ok(()) } else { fail(COMES_LATER) } }

/// Runs the root helper through pkexec; its JSON answer, or its error. The arguments and the text on its stdin are all
/// it's given; it checks everything again.
pub fn root(args: &[&str], stdin: &str) -> Res<Obj> {
    need_helper()?;
    let h = root_helper();
    let mut c: Vec<&str> = if euid() == 0 { vec![&h] } else { vec!["pkexec", &h] };
    c.extend(args);
    let me = uid().to_string();
    let env: &[(&str, &str)] = if euid() == 0 { &[("PKEXEC_UID", &me)] } else { &[] };
    // From here something may really have been done: if this program broke now, asking again could do it twice.
    if !["drives", "format-plan", "ups-status", "backup-snapshots", "app-log"].contains(&args[0]) { crate::switch::done_once(); }
    let o = run_with(&c, 900.0, Some(stdin.as_bytes()), env).map_err(|e| Fail(format!("Couldn't ask for permission ({e})")))?;
    #[cfg(feature = "test-crash")]
    crate::switch::crash_after_answer();
    let v = o.out.trim().lines().filter(|l| l.starts_with('{')).last().and_then(|l| serde_json::from_str::<Value>(l).ok()).and_then(|v| v.as_object().cloned());
    let Some(v) = v else {
        return fail(if o.code == 126 || o.code == 127 { "Not allowed (Hearth's polkit rule is missing, or it was cancelled)" } else { "That didn't work" });
    };
    if !truthy(v.get("ok")) { return fail(Some(s_of(v.get("error"))).filter(|e| !e.is_empty()).unwrap_or("That didn't work")); }
    Ok(v)
}

// ---- which folders may be shared

const FORBIDDEN: [&str; 19] = ["/etc", "/usr", "/boot", "/sysroot", "/ostree", "/proc", "/sys", "/dev", "/root", "/bin", "/sbin",
    "/lib", "/lib64", "/opt", "/srv", "/var/lib", "/var/log", "/var/cache", "/var/roothome"];
const SYSTEM_MOUNTS: [&str; 9] = ["/sysroot", "/", "/boot", "/boot/efi", "/efi", "/usr", "/var", "/var/home", "/etc"];
fn forbidden(real: &str) -> bool { FORBIDDEN.iter().any(|f| inside(real, f).is_some()) }

/// Letters (any language), digits, space and a few marks; nothing Samba or a shell would read as more than a name.
fn path_chars(p: &str) -> bool {
    let word = Regex::new(r"^[\p{L}\p{N}_ .\-+@,()/']$").expect("a fixed pattern");
    p.starts_with('/') && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '/' || word.is_match(c.encode_utf8(&mut [0; 4])))
}
fn dotted(p: &str) -> bool { let t = format!("{p}/"); t.contains("/../") || t.contains("/./") }
pub fn drive_bases(user: &str) -> [String; 4] { [format!("/run/media/{user}"), format!("/media/{user}"), "/mnt".into(), "/var/mnt".into()] }
fn hidden(rel: &str) -> bool { rel.split('/').any(|p| p.starts_with('.')) }

fn strip_subvol(src: &str) -> String { match (src.find('['), src.ends_with(']')) { (Some(i), true) => src[..i].into(), _ => src.into() } }
/// The device a path lives on ("/dev/nvme0n1p3"), or "".
fn mount_source(target: &str) -> String {
    let (code, out) = cmd(&["findmnt", "-n", "-o", "SOURCE", "--target", target], 10.0);
    if code != 0 { return String::new(); }
    strip_subvol(out.trim().lines().next().unwrap_or(""))
}
/// The whole disks under a device (a partition, LUKS, LVM...).
fn disks_of(dev: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    if !dev.starts_with("/dev/") { return found; }
    let (code, out) = cmd(&["lsblk", "-J", "-s", "-o", "NAME,TYPE", dev], 10.0);
    if code != 0 { return found; }
    let v: Value = serde_json::from_str(&out).unwrap_or_default();
    let mut stack: Vec<&Value> = list(v.get("blockdevices")).iter().collect();
    while let Some(n) = stack.pop() {
        if s_of(n.get("type")) == "disk" { found.insert(s_of(n.get("name")).to_string()); }
        stack.extend(list(n.get("children")));
    }
    found
}
/// The disks Hearth OS runs from: never shared, formatted or picked.
fn system_disks() -> HashSet<String> {
    SYSTEM_MOUNTS.iter().map(|m| mount_source(m)).filter(|s| !s.is_empty()).flat_map(|s| disks_of(&s)).collect()
}
fn on_system_disk(path: &str) -> bool { let sys = system_disks(); disks_of(&mount_source(path)).iter().any(|d| sys.contains(d)) }
fn is_mount(p: &str) -> bool {
    let (Ok(a), Ok(b)) = (std::fs::symlink_metadata(p), std::fs::symlink_metadata(join(p, ".."))) else { return false };
    !a.file_type().is_symlink() && (a.dev() != b.dev() || a.ino() == b.ino())
}

/// The real path of a folder that may be shared, or why it may not.
pub fn path_problem(path: &str, user: &str, home: &str) -> Res<String> {
    if !path.starts_with('/') || path.chars().count() > 400 { return fail("not a full path"); }
    if !path_chars(path) || dotted(path) { return fail("the path has characters a share can't have (like % $ ` ; | & < > \" or \\)"); }
    if path.split('/').any(|p| p != p.trim()) { return fail("a folder name in it starts or ends with a space (Samba would drop it)"); }
    let real = realpath(path);
    if real == "/" || forbidden(&real) { return fail("system folders are never shared"); }
    if !path_chars(&real) { return fail("the folder it points to has characters a share can't have"); }
    if !is_dir(&real) { return fail("that folder isn't there"); }
    let mut bases = vec![(realpath(home), true)];
    bases.extend(drive_bases(user).iter().map(|b| (realpath(b), false)));
    for (base, is_home) in bases {
        if real == base { return fail(format!("pick a folder inside it, not all of {}", if is_home { "your Home" } else { &base })); }
        let Some(rel) = inside(&real, &base) else { continue };
        if hidden(&rel) { return fail("hidden folders are never shared"); }
        if !is_home && on_system_disk(&real) { return fail("that folder is on the system drive (only folders in your Home can be shared from it)"); }
        return Ok(real);
    }
    fail("only folders in your Home or on a drive can be shared")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whole { Folder, Drive, Home, System }
impl Whole {
    pub fn id(self) -> &'static str { match self { Whole::Folder => "folder", Whole::Drive => "drive", Whole::Home => "home", Whole::System => "system" } }
    /// The confirmations Settings must have asked for first.
    pub fn needs(self) -> &'static [&'static str] { match self { Whole::Home => &["home"], Whole::System => &["system", "system-sure"], _ => &[] } }
}
pub fn share_path_problem(path: &str, user: &str, home: &str) -> Res<(String, Whole)> {
    if !path.starts_with('/') || path.chars().count() > 400 || !path_chars(path) || dotted(path) {
        return path_problem(path, user, home).and_then(|_| fail("not a full path"));
    }
    let real = realpath(path);
    if real == "/" { return Ok((real, Whole::System)); }
    if real == realpath(home) && is_dir(&real) && path_chars(&real) { return Ok((real, Whole::Home)); }
    let p = path_problem(path, user, home);
    let whole = is_drive_root(p.as_ref().unwrap_or(&real), user);
    match p { Ok(r) => Ok((r, if whole { Whole::Drive } else { Whole::Folder })), Err(_) if whole => Ok((real, Whole::Drive)), Err(e) => Err(e) }
}
/// Where a data drive is mounted (never the system's disks or its own mounts, never a folder Hearth keeps from sharing).
pub fn is_drive_root(real: &str, user: &str) -> bool {
    if real.is_empty() || SYSTEM_MOUNTS.contains(&real) || forbidden(real) || !path_chars(real) || !is_dir(real) || !is_mount(real) { return false; }
    if !drive_bases(user).iter().any(|b| { let b = realpath(b); real != b && inside(real, &b).is_some() }) || hidden(real) { return false; }
    !on_system_disk(real)
}
pub fn name_problem(name: &str) -> Res<()> {
    let b = name.as_bytes();
    if b.is_empty() || b.len() > 40 || !b[0].is_ascii_alphanumeric() || !b.iter().all(|c| c.is_ascii_alphanumeric() || b" _-".contains(c)) {
        return fail("a share's name is 1 to 40 letters, digits, spaces, - or _ (starting with a letter or digit)");
    }
    if ["global", "homes", "printers", "print$", "ipc$"].contains(&name.to_lowercase().as_str()) { return fail(format!("\"{name}\" is a name Samba keeps for itself")); }
    Ok(())
}
/// Hearth Storage's own Samba share names (so the two never clash).
pub fn storage_share_names() -> HashSet<String> {
    let t = std::fs::read_to_string("/etc/samba/hearth-storage.conf").unwrap_or_default();
    t.lines().filter_map(|l| l.strip_prefix('[')?.split_once(']')).map(|(n, _)| n.to_lowercase()).filter(|n| !n.is_empty()).collect()
}

/// REAL (its nearest folder that's there: PROBE) is inside a data drive: a place for a backup, never the system drive.
pub fn drive_target(real: &str, probe: &str, user: &str) -> bool {
    if real == "/" || forbidden(real) || !path_chars(real) || dotted(real) { return false; }
    for b in drive_bases(user) {
        let Some(rel) = inside(real, &realpath(&b)).filter(|r| r != ".") else { continue };
        return !hidden(&rel) && !on_system_disk(probe);
    }
    false
}

// ---- snapshots, games

fn mount_info(target: &str) -> (String, String) {
    let (code, out) = cmd(&["findmnt", "-n", "-J", "-o", "TARGET,FSTYPE,SOURCE", "--target", target], 10.0);
    let v: Value = if code == 0 { serde_json::from_str(&out).unwrap_or_default() } else { Value::Null };
    let f = list(v.get("filesystems")).first().cloned().unwrap_or_default();
    (s_of(f.get("target")).into(), s_of(f.get("fstype")).into())
}
pub struct Snap { pub rel: String, pub store: String }
/// Where a folder's snapshots are, or why its drive can't take any.
pub fn snap_info(path: &str) -> Res<Snap> {
    let (target, fs) = mount_info(path);
    if fs != "btrfs" { return fail(format!("This drive isn't btrfs, so snapshots aren't available for it ({})", if fs.is_empty() { "unknown" } else { &fs })); }
    let real = realpath(path);
    let top = if target.is_empty() { "/".to_string() } else { target };
    let mut cur = real.clone();
    // A btrfs subvolume's top folder has inode 256.
    while std::fs::metadata(&cur).map(|m| m.ino() != 256).unwrap_or(true) && cur != top {
        let parent = dirname(&cur);
        if parent == cur { break; }
        cur = parent;
    }
    if ["/", "/sysroot", "/usr", "/etc", ""].contains(&cur.as_str()) { return fail("That's the system's own volume, so snapshots aren't taken of it"); }
    Ok(Snap { rel: inside(&real, &cur).unwrap_or_else(|| ".".into()), store: join(&cur, ".hearth-snapshots") })
}
/// A snapshot's kind and time from its name ("daily-20261226-0300"), or None when it isn't one.
pub fn snap_name(name: &str) -> Option<(&str, Option<i64>)> {
    let (kind, rest) = name.split_once('-')?;
    let (d, t) = rest.split_once('-')?;
    if !["hourly", "daily", "weekly"].contains(&kind) || d.len() != 8 || t.len() != 4 || !(d.to_string() + t).bytes().all(|b| b.is_ascii_digit()) { return None; }
    Some((kind, local_time(&d[..4], &d[4..6], &d[6..], &t[..2], &t[2..], "0")))
}
/// time.mktime of a local date and time (daylight saving worked out by the system), or None for one that isn't real.
pub fn local_time(y: &str, mo: &str, d: &str, h: &str, mi: &str, s: &str) -> Option<i64> {
    let n = |t: &str| t.parse::<u32>().ok();
    let day = chrono::NaiveDate::from_ymd_opt(y.parse().ok()?, n(mo)?, n(d)?)?.and_hms_opt(n(h)?, n(mi)?, n(s)?)?;
    use chrono::TimeZone;
    chrono::Local.from_local_datetime(&day).earliest().or_else(|| chrono::Local.from_local_datetime(&(day + chrono::Duration::hours(1))).earliest()).map(|t| t.timestamp())
}
/// Game Mode or a game is running: gamescope, or Hearth's hearth-playing file.
pub fn game_running() -> bool {
    let pids = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()));
    if pids.into_iter().any(|e| std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| matches!(c.trim(), "gamescope" | "gamescope-wl"))) { return true; }
    std::fs::read_dir("/run/user").into_iter().flatten().flatten().any(|e| e.path().join("hearth-playing").exists())
}
fn resume_flag() -> std::path::PathBuf { env_or("XDG_RUNTIME_DIR", || format!("/run/user/{}", uid()).into()).join("hearth-home-server-resume") }
/// Let big jobs paused for your game run now (up to 4 hours), or pause them again. A flag, never a setting.
pub fn resume(on: bool) -> Res<Value> {
    if on { std::fs::write(resume_flag(), format!("{}\n", now_f() as i64))?; } else { let _ = std::fs::remove_file(resume_flag()); }
    Ok(json!({"resumed": on}))
}
pub fn resumed() -> bool { std::fs::symlink_metadata(resume_flag()).is_ok_and(|m| now_f() - m.mtime() as f64 - m.mtime_nsec() as f64 * 1e-9 < 4.0 * 3600.0) }

/// Used and total bytes over the different drives these folders are on.
pub fn fs_usage<'a>(paths: impl Iterator<Item = &'a str>) -> Value {
    let (mut seen, mut used, mut total) = (HashSet::new(), 0u64, 0u64);
    for p in paths {
        let Ok(c) = std::ffi::CString::new(p) else { continue };
        // SAFETY: a zeroed statvfs is a valid place for the call to fill in.
        let st = unsafe { let mut st: libc::statvfs = std::mem::zeroed(); if libc::statvfs(c.as_ptr(), &mut st) != 0 { continue; } st };
        if !seen.insert((st.f_fsid, st.f_blocks)) { continue; }
        total += st.f_blocks * st.f_frsize;
        used += (st.f_blocks - st.f_bfree) * st.f_frsize;
    }
    json!({"used": used, "total": total})
}
/// Network cards with a cable: their name and address.
pub fn wired_cards() -> Vec<(String, String)> {
    names("/sys/class/net").unwrap_or_default().into_iter().filter(|n| exists(&format!("/sys/class/net/{n}/device")) && !is_dir(&format!("/sys/class/net/{n}/wireless")))
        .map(|n| { let mac = std::fs::read_to_string(format!("/sys/class/net/{n}/address")).unwrap_or_default().trim().to_string(); (n, mac) }).collect()
}
const UPS_VENDORS: [(&str, &str); 8] = [("051d", "APC"), ("0764", "CyberPower"), ("0463", "Eaton"), ("09ae", "Tripp Lite"), ("06da", "Phoenixtec"), ("0d9f", "Powercom"), ("0665", "UPS"), ("10af", "Liebert")];
/// A UPS plugged in by USB (by its maker's id), or "". Seeing one turns nothing on.
pub fn ups_found() -> String {
    for d in std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten() {
        let read = |f: &str| std::fs::read_to_string(d.path().join(f)).unwrap_or_default().trim().to_string();
        let id = read("idVendor").to_lowercase();
        if let Some(v) = UPS_VENDORS.iter().find(|v| v.0 == id) { return cut(format!("{} {}", v.1, read("product")).trim(), 60); }
    }
    String::new()
}

// ---- services

fn systemctl(user: bool, rest: &[&str]) -> Vec<String> {
    let mut v = vec!["systemctl".to_string()];
    if user { v.push("--user".into()); }
    v.extend(rest.iter().map(|s| s.to_string()));
    v
}
fn strs(v: &[String]) -> Vec<&str> { v.iter().map(String::as_str).collect() }
pub fn unit_active(unit: &str, user: bool) -> bool { ask(&strs(&systemctl(user, &["is-active", "--quiet", unit])), 5.0).is_some_and(|o| o.code == 0) }
pub type Props = std::collections::HashMap<String, String>;
pub fn unit_show(unit: &str, user: bool) -> Props {
    let c = systemctl(user, &["show", "-p", "LoadState,ActiveState,SubState,Result,NRestarts,ExecMainStatus,ExecStart", unit]);
    let Some(o) = ask(&strs(&c), 5.0) else { return Props::new() };
    o.out.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}
/// Hearth's start-up check (hearth-etc-guard) left this service's settings out: an empty file of the same name hides them.
fn guard_hidden(unit: &str) -> bool {
    let real = format!("/etc/systemd/system/{unit}.service.d/hearth.conf");
    let early = format!("/run/systemd/generator.early/{unit}.service.d/hearth.conf");
    if !std::path::Path::new(&real).is_file() { return false; }
    std::fs::read_to_string(early).is_ok_and(|t| t.lines().all(|l| { let l = l.trim(); l.is_empty() || l.starts_with(['#', ';']) }))
}
/// Why a service that's on isn't running, in plain words ("" when running or just starting).
pub fn fail_reason(p: &Props, hidden: bool) -> String {
    let get = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let (act, sub, res) = (get("ActiveState"), get("SubState"), get("Result"));
    if matches!(act, "active" | "reloading") { return String::new(); }
    if hidden { return "Hearth's start-up check left out its settings when the PC started".into(); }
    if get("ExecStart").contains("/bin/false") && (act == "failed" || sub == "auto-restart" || !matches!(res, "" | "success")) {
        return "its settings weren't loaded, so it couldn't start".into();
    }
    if act == "activating" && sub != "auto-restart" { return String::new(); }
    match res {
        "start-limit-hit" => return "it failed to start 5 times in a row, so it was stopped".into(),
        "signal" | "core-dump" | "watchdog" => return "it crashed".into(),
        "timeout" => return "it took too long to start".into(),
        _ => {}
    }
    if res == "exit-code" || act == "failed" || sub == "auto-restart" {
        let st = get("ExecMainStatus");
        return if st.is_empty() || st == "0" { "it stopped with an error".into() } else { format!("it stopped with an error (exit code {st})") };
    }
    String::new()
}
/// The service's real state now, added to its entry: active, failing and why.
pub fn app_health(a: &mut Obj, unit: &str) {
    let p = unit_show(&format!("{unit}.service"), false);
    let active = if p.is_empty() { unit_active(&format!("{unit}.service"), false) } else { matches!(p.get("ActiveState").map(String::as_str), Some("active" | "reloading")) };
    a.insert("active".into(), active.into());
    let hidden = guard_hidden(unit);
    let why = if truthy(a.get("on")) && truthy(a.get("installed")) && !truthy(a.get("paused")) { fail_reason(&p, hidden) } else { String::new() };
    a.insert("failing".into(), (!why.is_empty()).into());
    a.insert("failReason".into(), why.into());
}

// ---- Tailscale

pub fn ts(args: &[&str], secs: f64) -> Res<Done> {
    if which("tailscale").is_none() { return fail("Tailscale isn't installed on this PC"); }
    let mut c = vec!["tailscale"];
    c.extend(args);
    run_with(&c, secs, Some(b""), &[]).map_err(|e| Fail(match e { Failed::TooLong => "Tailscale didn't answer".into(), e => e.to_string() }))
}
pub fn ts_status() -> Res<Obj> {
    if which("tailscale").is_none() { return Ok(obj_or_empty(Some(&json!({"installed": false})))); }
    let o = ts(&["status", "--json"], 6.0)?;
    let Some(j) = serde_json::from_str::<Value>(&o.out).ok().and_then(|v| v.as_object().cloned()) else {
        return Ok(obj_or_empty(Some(&json!({"installed": true, "running": false, "state": "Stopped"}))));
    };
    let or = |v: Option<&Value>, d: Value| if truthy(v) { v.cloned().unwrap_or(d) } else { d };
    let me = obj_or_empty(j.get("Self"));
    let uid = me.get("UserID").map(dumps).unwrap_or_default();
    let login = j.get("User").and_then(|u| u.get(uid)).and_then(|u| u.get("LoginName")).cloned().unwrap_or_else(|| "".into());
    let dns = |m: &Obj| s_of(m.get("DNSName")).trim_end_matches('.').to_string();
    let mut peers: Vec<Value> = obj_or_empty(j.get("Peer")).values().filter_map(Value::as_object).map(|p| json!({
        "name": or(p.get("HostName"), "".into()), "dns": dns(p), "os": or(p.get("OS"), "".into()), "ips": or(p.get("TailscaleIPs"), json!([])),
        "online": truthy(p.get("Online")), "lastSeen": or(p.get("LastSeen"), "".into()), "exitNode": truthy(p.get("ExitNode"))})).collect();
    peers.sort_by_key(|p| (p["online"] != json!(true), s_of(p.get("name")).to_lowercase()));
    let tailnet = j.get("CurrentTailnet").and_then(|t| t.get("Name")).cloned().unwrap_or_else(|| "".into());
    Ok(obj_or_empty(Some(&json!({"installed": true, "running": true, "state": or(j.get("BackendState"), "".into()), "authUrl": or(j.get("AuthURL"), "".into()),
        "login": login, "tailnet": tailnet, "name": or(me.get("HostName"), "".into()), "dns": dns(&me), "ips": or(me.get("TailscaleIPs"), json!([])), "peers": peers}))))
}
pub fn ts_ping() -> Res<Value> {
    let st = ts_status()?;
    let targets: Vec<(String, String)> = list(st.get("peers")).iter().filter(|p| truthy(p.get("online")) && truthy(p.get("ips")))
        .map(|p| (s_of(p.get("name")).to_string(), s_of(list(p.get("ips")).first()).to_string())).take(16).collect();
    let mut out = Obj::new();
    for part in targets.chunks(8) {
        let jobs: Vec<_> = part.iter().cloned().map(|(n, ip)| std::thread::spawn(move || (n, ping_one(&ip)))).collect();
        for j in jobs { if let Ok((n, r)) = j.join() { out.insert(n, r); } }
    }
    Ok(json!({"pings": out}))
}
fn ping_one(ip: &str) -> Value {
    let Ok(o) = ts(&["ping", "-c", "1", "--timeout=3s", ip], 6.0) else { return Value::Null };
    let both = o.out.clone() + &o.err;
    let ms = Regex::new(r"in ([0-9.]+)\s*ms").ok().and_then(|r| r.captures(&both)?[1].parse::<f64>().ok());
    match ms { Some(ms) => json!({"ms": ms.round_ties_even() as i64, "via": if o.out.contains("DERP") { "relay" } else { "direct" }}), None => Value::Null }
}

/// Your other Hearth devices, for backups and folder sync: the Hearth network's, then Tailscale's that it doesn't have.
pub fn my_devices() -> Vec<Value> {
    let mut out: Vec<Value> = net::peers().iter().filter(|p| s_of(p.get("via")) != "tailscale" || matches!(p.get("os").and_then(Value::as_str), None | Some("linux" | ""))).filter_map(|p| {
        let name = Some(s_of(p.get("host"))).filter(|h| !h.is_empty()).unwrap_or(s_of(p.get("name")));
        (!name.is_empty()).then(|| json!({"kind": "hearth", "peer": name, "label": p["name"], "online": p["online"], "via": p["via"], "address": p["address"]}))
    }).collect();
    if out.iter().any(|d| d["via"] == "tailscale") { return out; }
    // Tailscale's own list (with its OS), when there were none of them above.
    let Ok(st) = ts_status() else { return out };
    let seen: HashSet<String> = out.iter().map(|d| s_of(d.get("label")).to_lowercase()).collect();
    for p in list(st.get("peers")) {
        let (name, dns) = (s_of(p.get("name")), s_of(p.get("dns")));
        if !matches!(s_of(p.get("os")), "linux" | "") || (name.is_empty() && dns.is_empty()) || seen.contains(&name.to_lowercase()) { continue; }
        let ip = list(p.get("ips")).iter().map(|x| s_of(Some(x))).find(|x| x.starts_with("100.")).unwrap_or("");
        out.push(json!({"kind": "hearth", "peer": if dns.is_empty() { name } else { dns }, "label": name, "online": p["online"], "via": "tailscale", "address": ip}));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_folders_hidden_folders_and_odd_names_are_never_shared() {
        let d = tempfile::tempdir().unwrap();
        let home = realpath(&text(d.path()));
        for p in ["Videos", ".ssh", "Media/.secret", "a b"] { std::fs::create_dir_all(join(&home, p)).unwrap(); }
        std::os::unix::fs::symlink("/etc", join(&home, "link")).unwrap();
        assert_eq!(path_problem(&join(&home, "Videos"), "sam", &home), Ok(join(&home, "Videos")));
        assert!(path_problem(&join(&home, "a b"), "sam", &home).is_ok());
        for p in ["/", "/etc", "/etc/ssh", "/usr/share", "/var/lib/hearth", "Videos", ""] { assert!(path_problem(p, "sam", &home).is_err(), "{p}"); }
        for p in [".ssh", "Media/.secret", "link", "gone", "Videos/../.ssh", "x$(id)", "x%u", "x;y", "x\ny", " x", "e\u{301}"] { assert!(path_problem(&join(&home, p), "sam", &home).is_err(), "{p}"); }
        assert_eq!(path_problem(&home, "sam", &home), Err(Fail("pick a folder inside it, not all of your Home".into())));
        assert_eq!(share_path_problem(&home, "sam", &home), Ok((home.clone(), Whole::Home)));
        assert_eq!(share_path_problem("/", "sam", &home), Ok(("/".into(), Whole::System)));
        assert!(share_path_problem("/etc", "sam", &home).is_err());
    }

    #[test]
    fn a_failing_service_says_why() {
        let p = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Props>();
        assert_eq!(fail_reason(&p(&[("ActiveState", "active")]), true), "");
        assert_eq!(fail_reason(&p(&[("ActiveState", "activating"), ("SubState", "start")]), false), "");
        assert_eq!(fail_reason(&p(&[("ActiveState", "activating"), ("SubState", "auto-restart"), ("ExecMainStatus", "203")]), false), "it stopped with an error (exit code 203)");
        assert_eq!(fail_reason(&p(&[("ActiveState", "failed"), ("Result", "start-limit-hit")]), false), "it failed to start 5 times in a row, so it was stopped");
    }

    #[test]
    fn snapshot_names() {
        assert!(matches!(snap_name("daily-20261226-0300"), Some(("daily", Some(_)))));
        assert!(matches!(snap_name("daily-20261399-0300"), Some(("daily", None))));
        for n in ["yearly-20261226-0300", "daily-2026-0300", "../daily-20261226-0300", "daily-20261226-0300x"] { assert!(snap_name(n).is_none(), "{n}"); }
    }
}
