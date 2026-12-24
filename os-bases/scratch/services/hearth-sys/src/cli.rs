//! The tools Settings, Mantel and hearth-admin call, answering the way the usual ones do (systemd's timedatectl,
//! localectl and hostnamectl, power-profiles-daemon's powerprofilesctl, brightnessctl, udisks' udisksctl). They ask the
//! services over the message bus, so who may change what is decided in one place.

use crate::store;
use std::collections::HashMap;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

type R = Result<(), String>;

fn bus() -> Result<Connection, String> {
    Connection::system().map_err(|e| format!("Failed to connect to bus: {e}"))
}

/// The service's own words when it says no.
fn plain(e: zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(name, Some(text), _) => {
            if name.as_str().ends_with("AccessDenied") { format!("Access denied: {text}") } else { text }
        }
        zbus::Error::FDO(e) => e.to_string(),
        e => e.to_string(),
    }
}

fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, dest: &str, path: &str, iface: &str, method: &str, body: &B) -> Result<zbus::Message, String> {
    c.call_method(Some(dest), path, Some(iface), method, body).map_err(plain)
}

fn prop(c: &Connection, dest: &str, path: &str, iface: &str, name: &str) -> Result<OwnedValue, String> {
    call(c, dest, path, "org.freedesktop.DBus.Properties", "Get", &(iface, name))?.body().deserialize::<OwnedValue>().map_err(|e| e.to_string())
}

fn text(v: &OwnedValue) -> String {
    match &**v {
        Value::Str(s) => s.to_string(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::U64(n) => n.to_string(),
        Value::U32(n) => n.to_string(),
        v => v.to_string(),
    }
}

/// -p NAME, --property=NAME (also a,b) and --value, as the systemd tools take them; the rest in order.
fn options(args: &[String]) -> (Vec<String>, bool, Vec<String>) {
    let (mut want, mut value, mut rest) = (Vec::new(), false, Vec::new());
    let mut i = args.iter();
    while let Some(a) = i.next() {
        let mut add = |v: &str| want.extend(v.split(',').map(str::to_string));
        match a.as_str() {
            "-p" | "--property" => add(i.next().map(String::as_str).unwrap_or("")),
            "-P" => {
                add(i.next().map(String::as_str).unwrap_or(""));
                value = true;
            }
            "--value" => value = true,
            x if x.starts_with("--property=") => add(&x[11..]),
            x if x.starts_with("--no-") || x == "--quiet" => {}
            x => rest.push(x.to_string()),
        }
    }
    (want, value, rest)
}

pub fn timedatectl(args: &[String]) -> R {
    const D: &str = "org.freedesktop.timedate1";
    const P: &str = "/org/freedesktop/timedate1";
    let (want, value, rest) = options(args);
    let w: Vec<&str> = rest.iter().map(String::as_str).collect();
    if w == ["list-timezones"] {
        for z in crate::timedate::zones() {
            println!("{z}");
        }
        return Ok(());
    }
    let c = bus()?;
    match w.as_slice() {
        ["show"] => {
            for n in ["Timezone", "LocalRTC", "CanNTP", "NTP", "NTPSynchronized", "TimeUSec", "RTCTimeUSec"] {
                if want.is_empty() || want.iter().any(|x| x == n) {
                    let v = text(&prop(&c, D, P, D, n)?);
                    if value { println!("{v}") } else { println!("{n}={v}") }
                }
            }
            Ok(())
        }
        [] | ["status"] => {
            let g = |n: &str| prop(&c, D, P, D, n).map(|v| text(&v));
            let secs = g("TimeUSec")?.parse::<i64>().unwrap_or(0) / 1_000_000;
            println!("               Local time: {}", local(secs));
            println!("                Time zone: {}", g("Timezone")?);
            println!("System clock synchronized: {}", g("NTPSynchronized")?);
            println!("              NTP service: {}", if g("NTP")? == "yes" { "active" } else { "inactive" });
            println!("          RTC in local TZ: {}", g("LocalRTC")?);
            Ok(())
        }
        ["set-timezone", z] => call(&c, D, P, D, "SetTimezone", &(*z, true)).map(|_| ()),
        ["set-ntp", v] => call(&c, D, P, D, "SetNTP", &(yes(v)?, true)).map(|_| ()),
        ["set-local-rtc", v] => call(&c, D, P, D, "SetLocalRTC", &(yes(v)?, false, true)).map(|_| ()),
        ["set-time", t] => call(&c, D, P, D, "SetTime", &(parse_time(t).ok_or(format!("Failed to parse time specification '{t}'"))? * 1_000_000, false, true)).map(|_| ()),
        _ => Err("timedatectl status | show | list-timezones | set-timezone ZONE | set-ntp yes|no | set-time \"YYYY-MM-DD HH:MM:SS\"".into()),
    }
}

fn yes(v: &str) -> Result<bool, String> {
    match v {
        "true" | "yes" | "1" | "on" => Ok(true),
        "false" | "no" | "0" | "off" => Ok(false),
        _ => Err(format!("Failed to parse '{v}': yes or no")),
    }
}

/// The C library here is a small one that reads TZ and /etc/localtime itself.
fn local(secs: i64) -> String {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let mut b = [0u8; 64];
    let n = unsafe {
        libc::localtime_r(&(secs as _), &mut tm);
        libc::strftime(b.as_mut_ptr() as *mut libc::c_char, b.len(), c"%a %Y-%m-%d %H:%M:%S %Z".as_ptr(), &tm)
    };
    String::from_utf8_lossy(&b[..n]).to_string()
}

/// "YYYY-MM-DD HH:MM[:SS]" in this PC's time zone, as seconds since 1970.
fn parse_time(t: &str) -> Option<i64> {
    let (d, h) = t.trim().split_once(' ')?;
    let nums = |s: &str, c: char| s.split(c).map(|x| x.parse::<i32>().ok()).collect::<Option<Vec<_>>>();
    let (d, h) = (nums(d, '-')?, nums(h, ':')?);
    let ([y, mo, da], (hh, mm, ss)) = (<[i32; 3]>::try_from(d).ok()?, match h.as_slice() {
        [a, b] => (*a, *b, 0),
        [a, b, c] => (*a, *b, *c),
        _ => return None,
    });
    if !(1970..=2200).contains(&y) || !(1..=12).contains(&mo) || !(1..=31).contains(&da) || !(0..24).contains(&hh) || !(0..60).contains(&mm) || !(0..60).contains(&ss) {
        return None;
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, tm.tm_isdst) = (y - 1900, mo - 1, da, hh, mm, ss, -1);
    let r = unsafe { libc::mktime(&mut tm) };
    // February 30 comes back as March: not a day.
    (r >= 0 && tm.tm_mday == da).then_some(r as i64)
}

pub fn localectl(args: &[String]) -> R {
    const D: &str = "org.freedesktop.locale1";
    const P: &str = "/org/freedesktop/locale1";
    let (_, _, rest) = options(args);
    let w: Vec<&str> = rest.iter().map(String::as_str).collect();
    match w.as_slice() {
        ["list-locales"] => {
            let o = std::process::Command::new("/bin/locale").arg("-a").output().map_err(|e| e.to_string())?;
            print!("{}", String::from_utf8_lossy(&o.stdout));
            Ok(())
        }
        [] | ["status"] => {
            let c = bus()?;
            let l: Vec<String> = Vec::<String>::try_from(prop(&c, D, P, D, "Locale")?).map_err(|e| e.to_string())?;
            for (i, x) in l.iter().enumerate() {
                println!("{}{x}", if i == 0 { "System Locale: " } else { "               " });
            }
            let g = |n: &str| prop(&c, D, P, D, n).map(|v| text(&v)).map(|v| if v.is_empty() { "(unset)".into() } else { v });
            println!("    VC Keymap: {}\n   X11 Layout: {}", g("VConsoleKeymap")?, g("X11Layout")?);
            Ok(())
        }
        ["set-locale", l @ ..] if !l.is_empty() => {
            let l: Vec<String> = l.iter().map(|x| if x.contains('=') { x.to_string() } else { format!("LANG={x}") }).collect();
            call(&bus()?, D, P, D, "SetLocale", &(l, true)).map(|_| ())
        }
        ["set-keymap", k] => call(&bus()?, D, P, D, "SetVConsoleKeyboard", &(*k, "", true, true)).map(|_| ()),
        ["set-x11-keymap", layout, more @ ..] => {
            let m = |i: usize| more.get(i).copied().unwrap_or("");
            call(&bus()?, D, P, D, "SetX11Keyboard", &(*layout, m(0), m(1), m(2), true, true)).map(|_| ())
        }
        _ => Err("localectl status | list-locales | set-locale NAME=VALUE... | set-keymap MAP | set-x11-keymap LAYOUT [MODEL [VARIANT [OPTIONS]]]".into()),
    }
}

pub fn hostnamectl(args: &[String]) -> R {
    const D: &str = "org.freedesktop.hostname1";
    const P: &str = "/org/freedesktop/hostname1";
    let pretty = args.iter().any(|a| a == "--pretty");
    let stat = args.iter().any(|a| a == "--static");
    let w: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
    let c = bus()?;
    let g = |n: &str| prop(&c, D, P, D, n).map(|v| text(&v));
    match w.as_slice() {
        ["hostname" | "set-hostname", n] => {
            if pretty {
                return call(&c, D, P, D, "SetPrettyHostname", &(*n, true)).map(|_| ());
            }
            call(&c, D, P, D, "SetStaticHostname", &(*n, true)).map(|_| ())
        }
        ["hostname"] => {
            println!("{}", g(if pretty { "PrettyHostname" } else if stat { "StaticHostname" } else { "Hostname" })?);
            Ok(())
        }
        ["chassis"] => {
            println!("{}", g("Chassis")?);
            Ok(())
        }
        [] | ["status"] => {
            for (l, n) in [(" Static hostname", "StaticHostname"), (" Pretty hostname", "PrettyHostname"), ("         Chassis", "Chassis"), ("Operating System", "OperatingSystemPrettyName"), ("          Kernel", "KernelRelease"), (" Hardware Vendor", "HardwareVendor"), ("  Hardware Model", "HardwareModel")] {
                let v = g(n)?;
                if !v.is_empty() {
                    println!("{l}: {v}");
                }
            }
            Ok(())
        }
        _ => Err("hostnamectl status | hostname [NAME]".into()),
    }
}

pub fn powerprofilesctl(args: &[String]) -> R {
    const D: &str = "org.freedesktop.UPower.PowerProfiles";
    const P: &str = "/org/freedesktop/UPower/PowerProfiles";
    let w: Vec<&str> = args.iter().map(String::as_str).collect();
    let c = bus()?;
    let modes = || -> Result<Vec<(String, String)>, String> {
        let l = Vec::<HashMap<String, OwnedValue>>::try_from(prop(&c, D, P, D, "Profiles")?).map_err(|e| e.to_string())?;
        Ok(l.iter().map(|p| (p.get("Profile").map(text).unwrap_or_default(), p.get("Driver").map(text).unwrap_or_default())).collect())
    };
    match w.as_slice() {
        ["get"] => {
            println!("{}", text(&prop(&c, D, P, D, "ActiveProfile")?));
            Ok(())
        }
        [] | ["list"] => {
            let now = text(&prop(&c, D, P, D, "ActiveProfile")?);
            let l: Vec<String> = modes()?.iter().rev().map(|(m, d)| format!("{} {m}:\n    Driver:     {d}\n", if *m == now { "*" } else { " " })).collect();
            print!("{}", l.join("\n"));
            Ok(())
        }
        ["set", m] => call(&c, D, P, "org.freedesktop.DBus.Properties", "Set", &(D, "ActiveProfile", Value::from(*m))).map(|_| ()),
        // Runs a program with a mode held until it ends (games: performance).
        ["launch", rest @ ..] => {
            let mut mode = "performance".to_string();
            let mut i = 0;
            while i < rest.len() {
                match rest[i] {
                    "-p" | "--profile" => {
                        mode = rest.get(i + 1).unwrap_or(&"").to_string();
                        i += 2;
                    }
                    "-r" | "--reason" | "-i" | "--appid" => i += 2,
                    "--" => {
                        i += 1;
                        break;
                    }
                    _ => break,
                }
            }
            let prog = rest.get(i..).filter(|r| !r.is_empty()).ok_or("powerprofilesctl launch [-p MODE] PROGRAM...")?;
            if let Err(e) = call(&c, D, P, D, "HoldProfile", &(mode.as_str(), "a program asked", prog[0])) {
                eprintln!("{e}");
            }
            let s = std::process::Command::new(prog[0]).args(&prog[1..]).status().map_err(|e| format!("{}: {e}", prog[0]))?;
            std::process::exit(s.code().unwrap_or(1));
        }
        _ => Err("powerprofilesctl get | list | set MODE | launch [-p MODE] PROGRAM...".into()),
    }
}

/// A brightness asked for ("40%", "5%+", "5%-", "120", "+10", "10-") from what it is now.
pub fn brightness(spec: &str, now: u32, max: u32) -> Option<u32> {
    let (body, sign) = match (spec.strip_prefix('+'), spec.strip_prefix('-'), spec.strip_suffix('+'), spec.strip_suffix('-')) {
        (Some(b), ..) | (_, _, Some(b), _) => (b, 1),
        (_, Some(b), ..) | (_, _, _, Some(b)) => (b, -1),
        _ => (spec, 0),
    };
    let n: f64 = body.strip_suffix('%').unwrap_or(body).parse().ok().filter(|n: &f64| *n >= 0.0 && n.is_finite())?;
    let amount = if body.ends_with('%') { n * max as f64 / 100.0 } else { n };
    let v = if sign == 0 { amount } else { now as f64 + sign as f64 * amount };
    Some(v.round().clamp(0.0, max as f64) as u32)
}

pub fn brightnessctl(args: &[String]) -> R {
    let (mut machine, mut quiet, mut list, mut class, mut device, mut min) = (false, false, false, None, None, 0u32);
    let mut w = Vec::new();
    let mut i = args.iter().peekable();
    while let Some(a) = i.next() {
        match a.as_str() {
            "-m" | "--machine-readable" => machine = true,
            "-q" | "--quiet" => quiet = true,
            "-l" | "--list" => list = true,
            "-c" | "--class" => class = i.next().cloned(),
            "-d" | "--device" => device = i.next().cloned(),
            "-s" | "--save" | "-r" | "--restore" | "-e" | "--exponent" => {}
            x if x.starts_with("--class=") => class = Some(x[8..].to_string()),
            x if x.starts_with("--device=") => device = Some(x[9..].to_string()),
            x if x.starts_with("--min-value=") => min = x[12..].parse().unwrap_or(0),
            x if x.starts_with("-n") => min = x[2..].parse().unwrap_or(1),
            _ => w.push(a.as_str()),
        }
    }
    let mut all = Vec::new();
    for c in ["backlight", "leds"].iter().filter(|c| class.as_deref().is_none_or(|x| x == **c)) {
        let mut names: Vec<String> = std::fs::read_dir(store::at(&format!("/sys/class/{c}"))).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        // The graphics card's own control before the firmware's (acpi_video0 often does nothing).
        names.sort_by_key(|n| (n.starts_with("acpi_video"), n.clone()));
        all.extend(names.into_iter().filter(|n| device.as_deref().is_none_or(|d| d == n)).map(|n| (c.to_string(), n)));
    }
    let read = |c: &str, n: &str, f: &str| store::read(&store::at(&format!("/sys/class/{c}/{n}/{f}"))).parse::<u32>().unwrap_or(0);
    let show = |c: &str, n: &str| {
        let (now, max) = (read(c, n, "brightness"), read(c, n, "max_brightness").max(1));
        let pct = (now as f64 * 100.0 / max as f64).round() as u32;
        if machine {
            println!("{n},{c},{now},{pct}%,{max}");
        } else {
            println!("Device '{n}' of class '{c}':\n\tCurrent brightness: {now} ({pct}%)\n\tMax brightness: {max}\n");
        }
    };
    if list {
        all.iter().for_each(|(c, n)| show(c, n));
        return Ok(());
    }
    let (c, n) = all.first().ok_or("Failed to find a suitable device.")?;
    match w.as_slice() {
        [] | ["info"] | ["i"] => show(c, n),
        ["get"] | ["g"] => println!("{}", read(c, n, "brightness")),
        ["max"] | ["m"] => println!("{}", read(c, n, "max_brightness")),
        ["set" | "s", v] => {
            let max = read(c, n, "max_brightness");
            let v = brightness(v, read(c, n, "brightness"), max).ok_or("Invalid value given")?.max(min.min(max));
            if std::fs::write(store::at(&format!("/sys/class/{c}/{n}/brightness")), v.to_string()).is_err() {
                call(&bus()?, "fun.hearth.System1", "/fun/hearth/System1", "fun.hearth.System1", "SetBrightness", &(c.as_str(), n.as_str(), v))?;
            }
            if !quiet {
                show(c, n);
            }
        }
        _ => return Err("brightnessctl [-m] [-q] [-c CLASS] [-d DEVICE] [info | get | max | set VALUE]".into()),
    }
    Ok(())
}

/// The name servers in use (NetworkManager's resolv.conf), the way resolvectl says it. Nothing is kept between questions here,
/// so there's nothing to forget (flush-caches).
pub fn resolvectl(args: &[String]) -> R {
    use crate::mdns::{route, routes, ROUTES};
    // Names one device answers for (Hearth Link: `dns DEVICE SERVER`, `domain DEVICE ~hearth`, `revert DEVICE`).
    if let (Some(what @ ("dns" | "domain" | "default-route" | "revert")), Some(dev)) = (args.first().map(String::as_str), args.get(1)) {
        if dev.contains('/') || dev.starts_with('.') || !std::path::Path::new("/sys/class/net").join(dev).exists() {
            return Err(format!("Failed to resolve interface \"{dev}\": No such device"));
        }
        let f = std::path::Path::new(ROUTES).join(dev);
        let mut r = route(dev, &std::fs::read_to_string(&f).unwrap_or_default());
        match (what, &args[2..]) {
            ("revert", _) => {
                let _ = std::fs::remove_file(&f);
                return Ok(());
            }
            // Which device answers for the names nobody claims: the ones that say "~." (NetworkManager's come after).
            ("default-route", _) => return Ok(()),
            ("dns", []) => {
                println!("Link ({dev}): {}", r.server.map(|s| s.to_string()).unwrap_or_default());
                return Ok(());
            }
            ("domain", []) => {
                println!("Link ({dev}): {}", r.names.join(" "));
                return Ok(());
            }
            ("dns", [s, ..]) => r.server = Some(s.parse().or_else(|_| s.parse().map(|a: std::net::IpAddr| (a, 53).into())).map_err(|_| format!("{s} isn't a server's address"))?),
            (_, names) => {
                if names.iter().any(|n| !n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b))) {
                    return Err("that isn't a name".into());
                }
                r.names = names.to_vec();
            }
        }
        std::fs::create_dir_all(ROUTES).map_err(|e| e.to_string())?;
        let t = format!("{}names {}\n", r.server.map(|s| format!("server {s}\n")).unwrap_or_default(), r.names.join(" "));
        let new = std::path::Path::new(ROUTES).with_extension(format!("new-{}", std::process::id()));
        return std::fs::write(&new, t).and_then(|_| std::fs::rename(&new, &f)).map_err(|e| e.to_string());
    }
    match args.first().map(String::as_str) {
        None | Some("status" | "dns") => {
            println!("Global: {}", name_servers(&store::read(&store::at("/etc/resolv.conf"))).join(" "));
            for r in routes() {
                println!("Link ({}): {}", r.device, r.server.map(|s| s.to_string()).unwrap_or_default());
            }
            Ok(())
        }
        Some("flush-caches") => Ok(()),
        Some("query") if args.len() > 1 => {
            let o = std::process::Command::new("/bin/getent").args(["ahosts", &args[1]]).output().map_err(|e| e.to_string())?;
            let mut a: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_whitespace().next().map(str::to_string)).collect();
            a.dedup();
            if a.is_empty() {
                return Err(format!("{}: resolve call failed: '{}' not found", args[1], args[1]));
            }
            a.iter().for_each(|x| println!("{}: {x}", args[1]));
            Ok(())
        }
        _ => Err("resolvectl dns [DEVICE [SERVER]] | domain DEVICE [~NAME...] | revert DEVICE | flush-caches | query NAME".into()),
    }
}

pub fn name_servers(conf: &str) -> Vec<String> {
    conf.lines().filter_map(|l| l.trim().strip_prefix("nameserver ")).map(|s| s.trim().to_string()).collect()
}

pub fn udisksctl(args: &[String]) -> R {
    const D: &str = "org.freedesktop.UDisks2";
    let (mut dev, mut file, mut opts, mut ro, mut ask, mut force) = (None, None, None, false, true, false);
    let mut w = Vec::new();
    let mut i = args.iter();
    while let Some(a) = i.next() {
        match a.as_str() {
            "-b" | "--block-device" => dev = i.next().cloned(),
            "-f" if args.first().is_some_and(|a| a == "loop-setup") => file = i.next().cloned(),
            "--file" => file = i.next().cloned(),
            "-o" | "--options" => opts = i.next().cloned(),
            "-t" | "--filesystem-type" => {
                i.next();
            }
            "-r" | "--read-only" => ro = true,
            "-f" | "--force" => force = true,
            "--no-user-interaction" => ask = false,
            x => w.push(x),
        }
    }
    let c = bus()?;
    let mut o: HashMap<&str, Value> = HashMap::new();
    if !ask {
        o.insert("auth.no_user_interaction", Value::from(true));
    }
    if ro {
        o.insert("read-only", Value::from(true));
    }
    if force {
        o.insert("force", Value::from(true));
    }
    if let Some(x) = &opts {
        o.insert("options", Value::from(x.as_str()));
    }
    let need = |d: &Option<String>| -> Result<(String, String), String> {
        let d = d.clone().ok_or("Error: say which with -b /dev/...")?;
        let real = std::fs::canonicalize(&d).map_err(|e| format!("Error looking up object for device {d}: {e}"))?.display().to_string();
        let n = real.trim_start_matches("/dev/").to_string();
        let p = format!("/org/freedesktop/UDisks2/block_devices/{}", n.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("_{b:02x}") }).collect::<String>());
        Ok((real, p))
    };
    match w.as_slice() {
        ["mount"] => {
            let (d, p) = need(&dev)?;
            let at: String = call(&c, D, &p, "org.freedesktop.UDisks2.Filesystem", "Mount", &(o,))?.body().deserialize().map_err(|e| e.to_string())?;
            println!("Mounted {d} at {at}");
        }
        ["unmount"] => {
            let (d, p) = need(&dev)?;
            call(&c, D, &p, "org.freedesktop.UDisks2.Filesystem", "Unmount", &(o,))?;
            println!("Unmounted {d}.");
        }
        ["power-off"] => {
            let (_, p) = need(&dev)?;
            let drive = OwnedObjectPath::try_from(prop(&c, D, &p, "org.freedesktop.UDisks2.Block", "Drive")?).map_err(|e| e.to_string())?;
            call(&c, D, drive.as_str(), "org.freedesktop.UDisks2.Drive", "PowerOff", &(o,))?;
        }
        ["loop-setup"] => {
            let f = file.ok_or("Error: say which with -f FILE")?;
            let open = std::fs::OpenOptions::new().read(true).write(!ro).open(&f).map_err(|e| format!("Error opening file {f}: {e}"))?;
            let fd = zbus::zvariant::Fd::from(std::os::fd::OwnedFd::from(open));
            let p: OwnedObjectPath = call(&c, D, "/org/freedesktop/UDisks2/Manager", "org.freedesktop.UDisks2.Manager", "LoopSetup", &(fd, o))?.body().deserialize().map_err(|e| e.to_string())?;
            println!("Mapped file {f} as /dev/{}.", p.as_str().rsplit('/').next().unwrap_or(""));
        }
        ["loop-delete"] => {
            let (_, p) = need(&dev)?;
            call(&c, D, &p, "org.freedesktop.UDisks2.Loop", "Delete", &(o,))?;
        }
        ["status"] => {
            println!("MODEL                     SERIAL               DEVICE\n--------------------------------------------------------------------------");
            let l: Vec<OwnedObjectPath> = call(&c, D, "/org/freedesktop/UDisks2/Manager", "org.freedesktop.UDisks2.Manager", "GetBlockDevices", &(HashMap::<&str, Value>::new(),))?.body().deserialize().map_err(|e| e.to_string())?;
            for p in l {
                let n = p.as_str().rsplit('/').next().unwrap_or("").to_string();
                let r = |f: &str| store::read(&std::path::Path::new("/sys/block").join(&n).join("device").join(f));
                if std::path::Path::new("/sys/block").join(&n).exists() && !n.starts_with("loop") {
                    println!("{:<25} {:<20} {n}", r("model"), r("serial"));
                }
            }
        }
        _ => return Err("udisksctl status | mount -b DEVICE | unmount -b DEVICE | power-off -b DEVICE | loop-setup [-r] -f FILE | loop-delete -b DEVICE".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_the_way_mantel_asks() {
        assert_eq!(brightness("40%", 0, 1000), Some(400));
        assert_eq!(brightness("5%+", 400, 1000), Some(450));
        assert_eq!(brightness("5%-", 20, 1000), Some(0));
        assert_eq!(brightness("+10%", 950, 1000), Some(1000));
        assert_eq!(brightness("120", 0, 1000), Some(120));
        assert_eq!((brightness("x", 1, 2), brightness("", 1, 2)), (None, None));
    }

    #[test]
    fn name_servers_in_use() {
        assert_eq!(name_servers("# made by NetworkManager\nsearch lan\nnameserver 192.168.1.1\nnameserver fe80::1%eth0\n"), ["192.168.1.1", "fe80::1%eth0"]);
    }

    #[test]
    fn times() {
        std::env::set_var("TZ", "UTC0");
        assert_eq!(parse_time("2026-12-23 08:00:00"), Some(1_798_012_800));
        assert_eq!(parse_time("2026-12-23 08:00"), Some(1_798_012_800));
        assert_eq!((parse_time("2026-02-30 08:00"), parse_time("soon"), parse_time("2026-12-23")), (None, None, None));
    }

    #[test]
    fn options_the_way_systemds_tools_take_them() {
        let v = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(options(&v("show -p Timezone --value")), (vec!["Timezone".to_string()], true, vec!["show".to_string()]));
        assert_eq!(options(&v("show -p Timezone -p NTP")).0.len(), 2);
    }
}
