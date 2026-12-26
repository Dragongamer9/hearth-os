//! systemd's unit files, as much of them as Hearth's helpers, the Hearth Store's apps and other projects' services use:
//! read into the same Service the manager runs (services.rs). What it doesn't have (sandboxing, slices, sockets) is
//! passed over: the program still runs.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use crate::services::{words, Exec, Kind, Ready, Restart, Service};

/// Whose manager it is: what %h, %U, %t and the rest mean.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub home: String,
    pub user: String,
    pub uid: u32,
    pub runtime: String,
    pub system: bool,
}

impl Ctx {
    pub fn system() -> Ctx {
        Ctx { home: "/root".into(), user: "root".into(), uid: 0, runtime: "/run".into(), system: true }
    }
}

/// A unit file as (section, setting, value) in order.
pub struct Sections(Vec<(String, String, String)>);

/// Reads the sections; a line ending in \ goes on in the next one.
pub fn sections(text: &str) -> Sections {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut line = String::new();
    for raw in text.lines() {
        let t = raw.trim();
        if line.is_empty() && (t.is_empty() || t.starts_with('#') || t.starts_with(';')) {
            continue;
        }
        if !line.is_empty() && (t.starts_with('#') || t.starts_with(';')) {
            continue;
        }
        if let Some(part) = t.strip_suffix('\\') {
            line.push_str(part);
            line.push(' ');
            continue;
        }
        line.push_str(t);
        let l = std::mem::take(&mut line);
        if let Some(s) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = s.to_string();
        } else if let Some((k, v)) = l.split_once('=') {
            out.push((section.clone(), k.trim().to_string(), v.trim().to_string()));
        }
    }
    Sections(out)
}

impl Sections {
    /// Every value of a setting; an empty one clears those before it, as systemd does.
    pub fn all(&self, section: &str, key: &str) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for (s, k, val) in &self.0 {
            if s == section && k == key {
                if val.is_empty() {
                    v.clear();
                } else {
                    v.push(val.clone());
                }
            }
        }
        v
    }
    pub fn one(&self, section: &str, key: &str) -> Option<String> {
        self.all(section, key).pop()
    }
    pub fn starting_with(&self, section: &str, prefix: &str) -> Vec<(String, String)> {
        self.0.iter().filter(|(s, k, v)| s == section && k.starts_with(prefix) && !v.is_empty()).map(|(_, k, v)| (k.clone(), v.clone())).collect()
    }
}

/// %h, %u, %U, %t, %S, %C, %E, %i, %I, %n, %N, %p, %H, %%.
pub fn specifiers(text: &str, name: &str, ctx: &Ctx) -> String {
    let (base, instance) = match name.split_once('@') {
        Some((b, i)) => (b.to_string(), i.to_string()),
        None => (name.to_string(), String::new()),
    };
    let mut out = String::new();
    let mut it = text.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('h') => out.push_str(&ctx.home),
            Some('u') => out.push_str(&ctx.user),
            Some('U') => out.push_str(&ctx.uid.to_string()),
            Some('t') => out.push_str(&ctx.runtime),
            Some('S') => out.push_str(&if ctx.system { "/var/lib".into() } else { format!("{}/.local/state", ctx.home) }),
            Some('C') => out.push_str(&if ctx.system { "/var/cache".into() } else { format!("{}/.cache", ctx.home) }),
            Some('E') => out.push_str(&if ctx.system { "/etc".into() } else { format!("{}/.config", ctx.home) }),
            Some('L') => out.push_str(&if ctx.system { "/var/log".into() } else { format!("{}/.local/state/log", ctx.home) }),
            Some('i') => out.push_str(&instance),
            Some('I') => out.push_str(&unescape(&instance)),
            Some('n') => out.push_str(&format!("{name}.service")),
            Some('N') => out.push_str(name),
            Some('p') => out.push_str(&base),
            Some('H') => out.push_str(std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim()),
            Some('b') => out.push_str(&std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().replace('-', "")),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// systemd's escaping of names (`-` is a slash, `\x2d` a dash).
pub fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1) == Some(&b'x') && i + 3 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 2..i + 4]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(if b[i] == b'-' { b'/' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// "5min 20s", "90", "500ms", "infinity".
pub fn span(text: &str) -> Option<Duration> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("infinity") {
        return None;
    }
    let mut total = 0f64;
    let mut num = String::new();
    let mut unit = String::new();
    let mut any = false;
    let mut add = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() {
            return if unit.is_empty() { Some(()) } else { None };
        }
        let n: f64 = num.parse().ok()?;
        let k = match unit.as_str() {
            "" | "s" | "sec" | "second" | "seconds" => 1.0,
            "ms" | "msec" => 0.001,
            "us" | "usec" => 0.000001,
            "m" | "min" | "minute" | "minutes" => 60.0,
            "h" | "hr" | "hour" | "hours" => 3600.0,
            "d" | "day" | "days" => 86400.0,
            "w" | "week" | "weeks" => 604800.0,
            "M" | "month" | "months" => 2629800.0,
            _ => return None,
        };
        total += n * k;
        any = true;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() || c == '.' {
            if !unit.is_empty() {
                add(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        } else if !unit.is_empty() {
            add(&mut num, &mut unit)?;
        }
    }
    add(&mut num, &mut unit)?;
    any.then(|| Duration::from_secs_f64(total))
}

/// `$VAR` as a word of its own is split into words, `${VAR}` stays one (as systemd does), `$$` is a dollar.
pub fn expand(argv: &[String], env: &BTreeMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    // A shell's own command line keeps its $: `sh -c "echo $HOME"` is the shell's to read.
    let shell = argv.first().is_some_and(|a| a.ends_with("/sh") || a.ends_with("/bash")) && argv.get(1).is_some_and(|a| a.starts_with('-') && a.contains('c'));
    for a in argv {
        if shell {
            out.push(a.replace("$$", "$"));
            continue;
        }
        if let Some(v) = a.strip_prefix('$').filter(|v| plain(v)) {
            out.extend(env.get(v).map(|t| words(t)).unwrap_or_default());
            continue;
        }
        let mut s = String::new();
        let mut rest = a.as_str();
        while let Some(i) = rest.find('$') {
            s.push_str(&rest[..i]);
            rest = &rest[i + 1..];
            if let Some(r) = rest.strip_prefix('$') {
                s.push('$');
                rest = r;
            } else if let Some((v, r)) = rest.strip_prefix('{').and_then(|r| r.split_once('}')) {
                s.push_str(env.get(v).map(String::as_str).unwrap_or(""));
                rest = r;
            } else {
                s.push('$');
            }
        }
        s.push_str(rest);
        out.push(s);
    }
    out
}

fn exec(v: &str, name: &str, ctx: &Ctx) -> Exec {
    let mut v = v.trim();
    let mut ignore = false;
    let mut own_name = false;
    let mut full = false;
    while let Some(c) = v.chars().next() {
        match c {
            '-' => ignore = true,
            '@' => own_name = true,
            '+' | '!' => full = true,
            ':' => {}
            _ => break,
        }
        v = v[1..].trim_start();
    }
    let mut argv: Vec<String> = words(v).iter().map(|w| specifiers(w, name, ctx)).collect();
    if own_name && argv.len() > 1 {
        argv.remove(1);
    }
    Exec { argv, ignore, full }
}

fn list(values: &[String]) -> Vec<String> {
    values.iter().flat_map(|v| v.split_whitespace()).map(|n| n.trim_end_matches(".service").to_string()).collect()
}

pub fn service(name: &str, text: &str, ctx: &Ctx) -> Result<Service, String> {
    let sec = sections(text);
    let mut s = Service::new(name);
    let sp = |v: &str| specifiers(v, name, ctx);
    if let Some(d) = sec.one("Unit", "Description") {
        s.description = sp(&d);
    }
    let kind = sec.one("Service", "Type").unwrap_or_else(|| if sec.all("Service", "BusName").is_empty() { "simple".into() } else { "dbus".into() });
    let bus = sec.one("Service", "BusName").map(|b| sp(&b));
    match kind.as_str() {
        "oneshot" => s.kind = Kind::Oneshot,
        "forking" => s.kind = Kind::Forking,
        "notify" | "notify-reload" => s.ready = Ready::Notify,
        "dbus" => {
            if let Some(b) = &bus {
                s.ready = Ready::Bus(b.clone());
            }
        }
        _ => {}
    }
    let ex = |key: &str| -> Vec<Exec> { sec.all("Service", key).iter().map(|v| exec(v, name, ctx)).filter(|e| !e.argv.is_empty()).collect() };
    s.check = ex("ExecCondition");
    s.pre = ex("ExecStartPre");
    s.run = ex("ExecStart");
    s.post = ex("ExecStartPost");
    s.stop = ex("ExecStop");
    s.after_stop = ex("ExecStopPost");
    s.reload = ex("ExecReload");
    if s.run.is_empty() && s.kind != Kind::Oneshot {
        return Err(format!("{name}: it has no ExecStart="));
    }
    s.restart = match sec.one("Service", "Restart").as_deref() {
        Some("always") | Some("on-success") => Restart::Always,
        Some("on-failure") | Some("on-abnormal") | Some("on-abort") | Some("on-watchdog") => Restart::OnFailure,
        _ => Restart::Never,
    };
    let secs = |key: &str| sec.one("Service", key).as_deref().and_then(span);
    s.restart_wait = secs("RestartSec").unwrap_or(Duration::from_millis(250));
    s.stop_wait = secs("TimeoutStopSec").or(secs("TimeoutSec")).unwrap_or(Duration::from_secs(15));
    s.start_limit = secs("TimeoutStartSec").or(secs("TimeoutSec")).or(if s.kind == Kind::Oneshot { None } else { Some(Duration::from_secs(90)) });
    s.remain = matches!(sec.one("Service", "RemainAfterExit").as_deref(), Some("yes" | "true" | "1" | "on"));
    s.user = sec.one("Service", "User").map(|v| sp(&v)).unwrap_or_default();
    s.group = sec.one("Service", "Group").map(|v| sp(&v)).unwrap_or_default();
    s.groups = list(&sec.all("Service", "SupplementaryGroups"));
    if matches!(sec.one("Service", "DynamicUser").as_deref(), Some("yes" | "true")) && s.user.is_empty() {
        s.user = "nobody".into();
    }
    for v in sec.all("Service", "Environment") {
        for w in words(&v) {
            if let Some((k, x)) = w.split_once('=') {
                s.env.push((k.into(), sp(x)));
            }
        }
    }
    for v in sec.all("Service", "EnvironmentFile") {
        let v = sp(&v);
        match v.strip_prefix('-') {
            Some(f) => s.env_files.push((f.into(), true)),
            None => s.env_files.push((v, false)),
        }
    }
    s.dir = sec.one("Service", "WorkingDirectory").map(|v| if v.trim_start_matches('-') == "~" { ctx.home.clone() } else { sp(&v) }).unwrap_or_default();
    let base = |b: &str, key: &str| -> Vec<String> { sec.all("Service", key).iter().flat_map(|v| v.split_whitespace().map(str::to_string).collect::<Vec<_>>()).map(|d| format!("{b}/{}", sp(&d))).collect() };
    s.run_dirs = base(&ctx.runtime, "RuntimeDirectory");
    s.state_dirs = base(&specifiers("%S", name, ctx), "StateDirectory");
    s.state_dirs.extend(base(&specifiers("%C", name, ctx), "CacheDirectory"));
    s.state_dirs.extend(base(&specifiers("%L", name, ctx), "LogsDirectory"));
    s.pid_file = sec.one("Service", "PIDFile").map(|v| sp(&v)).unwrap_or_default();
    s.nice = sec.one("Service", "Nice").and_then(|v| v.parse().ok()).unwrap_or(0);
    s.ok_codes = sec.all("Service", "SuccessExitStatus").iter().flat_map(|v| v.split_whitespace().filter_map(|c| c.parse().ok()).collect::<Vec<i32>>()).collect();
    s.no_restart = sec.all("Service", "RestartPreventExitStatus").iter().flat_map(|v| v.split_whitespace().filter_map(|c| c.parse().ok()).collect::<Vec<i32>>()).collect();
    let limit = |key: &str| sec.one("Unit", key).or_else(|| sec.one("Service", key));
    s.tries = limit("StartLimitBurst").and_then(|v| v.parse().ok()).filter(|n| *n > 0).zip(limit("StartLimitIntervalSec").as_deref().and_then(span).filter(|d| !d.is_zero()));
    s.after = list(&sec.all("Unit", "After"));
    s.needs = list(&sec.all("Unit", "Requires"));
    s.needs.extend(list(&sec.all("Unit", "BindsTo")));
    s.wants = list(&sec.all("Unit", "Wants"));
    s.conflicts = list(&sec.all("Unit", "Conflicts"));
    s.conditions = sec.starting_with("Unit", "Condition").into_iter().chain(sec.starting_with("Unit", "Assert")).map(|(k, v)| format!("{k}={}", sp(&v))).collect();
    s.autostart = false; // only when something wants it (its links)
    Ok(s)
}

/// Why a Condition...= line keeps a unit from starting here, or nothing. One Hearth can't judge doesn't stop it.
pub fn condition_fails(line: &str) -> Option<String> {
    let (key, v) = line.split_once('=')?;
    let key = key.trim_start_matches("Assert").trim_start_matches("Condition");
    let v = v.trim_start_matches('|');
    let (not, v) = match v.strip_prefix('!') {
        Some(r) => (true, r),
        None => (false, v),
    };
    let p = Path::new(v);
    let glob = || {
        let (dir, pat) = (p.parent().unwrap_or(Path::new("/")), p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default());
        let (a, b) = pat.split_once('*').unwrap_or((pat.as_str(), ""));
        std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            if pat.contains('*') { n.len() >= a.len() + b.len() && n.starts_with(a) && n.ends_with(b) } else { n == pat }
        })
    };
    let holds = match key {
        "PathExists" => p.exists(),
        "PathExistsGlob" => glob(),
        "PathIsDirectory" => p.is_dir(),
        "PathIsMountPoint" => std::fs::read_to_string("/proc/self/mounts").unwrap_or_default().lines().any(|l| l.split(' ').nth(1) == Some(v)),
        "FileNotEmpty" => std::fs::metadata(p).is_ok_and(|m| m.len() > 0),
        "FileIsExecutable" => std::fs::metadata(p).is_ok_and(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0),
        "DirectoryNotEmpty" => std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some()),
        "KernelCommandLine" => std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == v || w.split_once('=').is_some_and(|(k, _)| k == v)),
        "User" => {
            let uid = unsafe { libc::geteuid() };
            v == uid.to_string() || (v == "root" && uid == 0) || (v == "@system" && uid < 1000)
        }
        _ => return None,
    };
    (holds == not).then(|| format!("{key}={}{v}", if not { "!" } else { "" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_file_is_read() {
        let ctx = Ctx { home: "/home/me".into(), user: "me".into(), uid: 1001, runtime: "/run/user/1001".into(), system: false };
        let t = "[Unit]\nDescription=Search for %u\nAfter=graphical-session.target dbus.service\nConditionPathExists=!%h/.off\n\n[Service]\nType=dbus\nBusName=org.x.Y\nExecStart=\nExecStart=-/usr/bin/python3 %h/a \\\n  --port 80 '%%'\nEnvironment=\"A=1 2\" B=%t/x\nEnvironmentFile=-%h/env\nRestart=on-failure\nRestartSec=5min 20s\nRuntimeDirectory=thing\nMemoryMax=1G\n[Install]\nWantedBy=default.target\n";
        let s = service("search", t, &ctx).unwrap();
        assert_eq!(s.description, "Search for me");
        assert_eq!(s.run, [Exec { argv: ["/usr/bin/python3", "/home/me/a", "--port", "80", "%"].map(String::from).to_vec(), ignore: true, full: false }]);
        assert_eq!(s.env, [("A".to_string(), "1 2".to_string()), ("B".into(), "/run/user/1001/x".into())]);
        assert_eq!((s.ready.clone(), s.restart, s.restart_wait), (Ready::Bus("org.x.Y".into()), Restart::OnFailure, Duration::from_secs(320)));
        assert_eq!(s.after, ["graphical-session.target", "dbus"]);
        assert_eq!(s.conditions, ["ConditionPathExists=!/home/me/.off"]);
        assert_eq!(s.run_dirs, ["/run/user/1001/thing"]);
        assert!(service("x", "[Service]\nType=simple\n", &ctx).is_err());
        let s = service("decky@1000", "[Service]\nUser=%i\nExecStart=/bin/x %I %p\n", &Ctx::system()).unwrap();
        assert_eq!((s.user.as_str(), s.run[0].argv.join(" ")), ("1000", "/bin/x 1000 decky".to_string()));
    }

    #[test]
<<<<<<< HEAD
    fn its_own_check_and_when_it_gives_up() {
        let t = "[Unit]\nStartLimitIntervalSec=300\nStartLimitBurst=4\n[Service]\nExecCondition=/bin/a enabled\nExecStart=/bin/a run\nRestartPreventExitStatus=3 4\n";
        let s = service("a", t, &Ctx::system()).unwrap();
        assert_eq!((s.check[0].argv.join(" "), s.no_restart.clone(), s.tries), ("/bin/a enabled".to_string(), vec![3, 4], Some((4, Duration::from_secs(300)))));
        assert_eq!(service("a", "[Unit]\nStartLimitIntervalSec=0\nStartLimitBurst=4\n[Service]\nExecStart=/bin/a\n", &Ctx::system()).unwrap().tries, None);
=======
    fn a_plus_runs_as_root_whoever_the_service_is() {
        // Home server's Ollama and Jellyfin load their firewall rule this way before they start
        let c = Ctx { home: "/root".into(), user: "root".into(), uid: 0, runtime: "/run".into(), system: true };
        assert!(exec("+/usr/sbin/nft -f /x", "a", &c).full && exec("-+/usr/bin/chcon x", "a", &c).full && exec("+-/bin/x", "a", &c).ignore);
        assert!(!exec("-/bin/x", "a", &c).full && !exec(":/bin/x", "a", &c).full);
>>>>>>> 69bfdb974565e4a8e0450c85aba9bc35e47e7ac2
    }

    #[test]
    fn spans_and_expansion() {
        assert_eq!(span("90"), Some(Duration::from_secs(90)));
        assert_eq!(span("500ms"), Some(Duration::from_millis(500)));
        assert_eq!(span("1h 30min"), Some(Duration::from_secs(5400)));
        assert_eq!(span("infinity"), None);
        assert_eq!(span("soon"), None);
        let env = BTreeMap::from([("A".to_string(), "x y".to_string())]);
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(expand(&v(&["/bin/p", "$A", "${A}z", "a$$b", "$NO"]), &env), v(&["/bin/p", "x", "y", "x yz", "a$b"]));
        assert_eq!(expand(&v(&["/bin/sh", "-c", "echo $A $((1+1))"]), &env), v(&["/bin/sh", "-c", "echo $A $((1+1))"]));
        assert_eq!(unescape("a-b\\x2dc"), "a/b-c");
    }

    #[test]
    fn conditions() {
        assert_eq!(condition_fails("ConditionPathExists=/"), None);
        assert!(condition_fails("ConditionPathExists=!/").is_some());
        assert!(condition_fails("ConditionPathExists=/no/such").is_some());
        assert_eq!(condition_fails("ConditionPathExistsGlob=/et*"), None);
        assert_eq!(condition_fails("ConditionSomethingNew=1"), None);
    }
}
