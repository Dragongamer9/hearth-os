//! hearth-ctl: the commands Hearth's helpers and other people's programs call to look after services, by the names they
//! know (it's `systemctl`, `journalctl`, `systemd-run`, `systemd-inhibit`, `systemd-cat`, `poweroff`, `reboot`, `halt`
//! and `shutdown` here), answered by Hearth's own service manager (hearth-init for the PC, hearth-session for yours).
//! The answers look like systemd's, because programs read them.

use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{exit, Command};
use std::time::{Duration, Instant};

use hearth_init::control::{ask, system_socket, user_socket};
use serde_json::{json, Value};

fn runtime() -> String {
    std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| format!("/run/user/{}", unsafe { libc::getuid() }))
}

fn socket(user: bool) -> PathBuf {
    if user { user_socket(&runtime()) } else { system_socket() }
}

fn fail(text: &str, code: i32) -> ! {
    eprintln!("{text}");
    exit(code)
}

fn root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Turning off, restarting, sleeping: asked of logind (elogind), which asks polkit whether you may and lets programs
/// that hold it up finish; root's `poweroff` from logind itself goes to hearth-init.
fn through_logind(what: &str, args: &[String]) -> ! {
    for p in ["/usr/bin/loginctl", "/bin/loginctl"] {
        if std::path::Path::new(p).exists() {
            let mut c = Command::new(p);
            if args.iter().any(|a| a == "-i" || a == "--ignore-inhibitors" || a == "--check-inhibitors=no") {
                c.arg("-i");
            }
            let e = c.arg(what).exec();
            fail(&format!("couldn't run loginctl: {e}"), 1);
        }
    }
    fail("There's no logind here to ask.", 1)
}

fn power(how: &str) -> ! {
    match ask(&system_socket(), &json!({"do": "power", "how": how})) {
        Ok(v) if v["error"].is_null() => exit(0),
        Ok(v) => fail(v["error"].as_str().unwrap_or(""), 1),
        Err(e) => fail(&e, 1),
    }
}

/// systemd's way of writing a moment: "Wed 2026-12-23 06:48:00 CST".
#[allow(deprecated)]
fn stamp(t: u64) -> String {
    if t == 0 {
        return String::new();
    }
    let t = t as libc::time_t;
    let mut buf = [0u8; 64];
    let n = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        libc::strftime(buf.as_mut_ptr() as *mut libc::c_char, 64, c"%a %Y-%m-%d %H:%M:%S %Z".as_ptr(), &tm)
    };
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn with_kind(u: &str) -> String {
    if [".service", ".timer", ".target", ".socket", ".path", ".mount", ".slice", ".scope"].iter().any(|e| u.ends_with(e)) { u.to_string() } else { format!("{u}.service") }
}

fn glob(pat: &str, name: &str) -> bool {
    match pat.split_once('*') {
        None => pat == name || with_kind(pat) == name,
        Some((a, b)) => name.strip_prefix(a).is_some_and(|r| if b.is_empty() { true } else { (0..=r.len()).filter(|i| r.is_char_boundary(*i)).any(|i| glob_rest(b, &r[i..])) }),
    }
}
fn glob_rest(pat: &str, name: &str) -> bool {
    if pat.contains('*') { glob(pat, name) } else { pat == name }
}

struct Opts {
    user: bool,
    quiet: bool,
    now: bool,
    no_block: bool,
    value: bool,
    all: bool,
    plain: bool,
    failed: bool,
    legend: bool,
    json: bool,
    props: Vec<String>,
    kinds: Vec<String>,
    states: Vec<String>,
    signal: i32,
    words: Vec<String>,
    given: Vec<String>,
}

fn opts(args: &[String]) -> Opts {
    let mut o = Opts { user: false, quiet: false, now: false, no_block: false, value: false, all: false, plain: false, failed: false, legend: true, json: false, props: vec![], kinds: vec![], states: vec![], signal: libc::SIGTERM, words: vec![], given: args.to_vec() };
    let mut it = args.iter().peekable();
    let list = |v: &str| v.split(',').map(str::to_string).collect::<Vec<_>>();
    while let Some(a) = it.next() {
        let (k, v) = match a.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        let mut value = || v.clone().or_else(|| it.next().cloned()).unwrap_or_default();
        match k {
            "--user" => o.user = true,
            "--system" | "--no-pager" | "--no-ask-password" | "--full" | "-l" | "-i" | "--ignore-inhibitors" | "--force" | "-f" | "--runtime" | "--wait" | "--check-inhibitors" | "--no-wall" | "--global" => {}
            "-q" | "--quiet" => o.quiet = true,
            "--now" => o.now = true,
            "--no-block" => o.no_block = true,
            "--value" => o.value = true,
            "-a" | "--all" => o.all = true,
            "--plain" => o.plain = true,
            "--failed" => o.failed = true,
            "--no-legend" => o.legend = false,
            "--legend" => o.legend = v.as_deref() != Some("false") && v.as_deref() != Some("no"),
            "-p" | "--property" => o.props.extend(list(&value())),
            "-t" | "--type" => o.kinds.extend(list(&value())),
            "--state" => o.states.extend(list(&value())),
            "-o" | "--output" => o.json = value().starts_with("json"),
            "-s" | "--signal" => {
                let s = value();
                o.signal = match s.trim_start_matches("SIG") {
                    "KILL" | "9" => libc::SIGKILL,
                    "HUP" | "1" => libc::SIGHUP,
                    "INT" | "2" => libc::SIGINT,
                    "USR1" | "10" => libc::SIGUSR1,
                    "USR2" | "12" => libc::SIGUSR2,
                    "STOP" => libc::SIGSTOP,
                    "CONT" => libc::SIGCONT,
                    _ => libc::SIGTERM,
                };
            }
            "--firmware-setup" => o.given.push("firmware-setup".into()),
            "-n" | "--lines" | "--root" | "--kill-whom" | "--kill-who" | "--job-mode" | "--message" => {
                value();
            }
            "-pMainPID" => o.props.push("MainPID".into()),
            _ if a.starts_with("-p") && a.len() > 2 && !a.starts_with("--") => o.props.extend(list(&a[2..])),
            _ if a.starts_with('-') => {}
            _ => o.words.push(a.clone()),
        }
    }
    o
}

fn go(o: &Opts, what: Value) -> Value {
    match ask(&socket(o.user), &what) {
        Ok(v) => v,
        Err(e) => {
            if !o.quiet {
                eprintln!("{e}");
            }
            exit(1)
        }
    }
}

/// Every property programs here ask for, systemd's names.
fn properties(i: &Value) -> Vec<(&'static str, String)> {
    let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
    let at = i["since"].as_u64().unwrap_or(0);
    let on = s("active") == "active";
    vec![
        ("Type", s("type")),
        ("Restart", String::new()),
        ("MainPID", i["pid"].to_string()),
        ("Result", s("result")),
        ("NRestarts", i["restarts"].to_string()),
        ("ExecMainStartTimestamp", stamp(at)),
        ("ExecMainPID", i["pid"].to_string()),
        ("ExecMainStatus", i["code"].to_string()),
        ("ExecMainCode", if i["code"] == json!(0) { "0" } else { "1" }.into()),
        ("User", s("user")),
        ("Id", s("id")),
        ("Names", s("id")),
        ("Description", s("description")),
        ("LoadState", s("load")),
        ("ActiveState", s("active")),
        ("SubState", s("sub")),
        ("FragmentPath", s("path")),
        ("UnitFileState", s("enabled")),
        ("StateChangeTimestamp", stamp(at)),
        ("ActiveEnterTimestamp", if on { stamp(at) } else { String::new() }),
        ("InactiveEnterTimestamp", if on { String::new() } else { stamp(at) }),
        ("NeedDaemonReload", "no".into()),
        ("CanStart", "yes".into()),
        ("StatusText", s("why")),
    ]
}

fn show(o: &Opts, i: &Value) {
    let all = properties(i);
    if o.props.is_empty() {
        for (k, v) in &all {
            println!("{k}={v}");
        }
        return;
    }
    // systemd prints them in its own order, not the order asked in.
    for (k, v) in &all {
        if o.props.iter().any(|p| p == k) {
            if o.value { println!("{v}") } else { println!("{k}={v}") }
        }
    }
}

fn log_of(user: bool, unit: &str) -> PathBuf {
    let n = unit.trim_end_matches(".service");
    if user { PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(format!(".local/state/hearth/log/{n}.log")) } else { PathBuf::from(format!("/run/log/{n}.log")) }
}

fn last_lines(p: &PathBuf, n: usize) -> Vec<String> {
    let t = String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    let l: Vec<&str> = t.lines().collect();
    l[l.len().saturating_sub(n)..].iter().map(|s| s.to_string()).collect()
}

/// --since's words in seconds: "@1798300000", or "5 min ago" and its like. 0: no limit (words it doesn't know too).
fn since_when(w: &str, now: u64) -> u64 {
    let w = w.trim();
    if let Ok(t) = w.trim_start_matches('@').parse() {
        return t;
    }
    let mut p = w.split_whitespace();
    // ("-60min" is the same as "60 min ago")
    let short = w.strip_prefix('-').map(|r| r.split_at(r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len())));
    let words = match short {
        Some((n, unit)) => (n.parse::<u64>().ok(), Some(unit.trim()), Some("ago")),
        None => (p.next().and_then(|n| n.parse::<u64>().ok()), p.next(), p.next()),
    };
    let (Some(n), Some(unit), Some("ago")) = words else { return 0 };
    let each = match unit.trim_end_matches('s') {
        "" | "sec" | "second" => 1,
        "m" | "min" | "minute" => 60,
        "h" | "hour" => 3600,
        "d" | "day" => 86400,
        _ => return 0,
    };
    now.saturating_sub(n * each)
}

/// What one program told the system's log (hearth-syslog's lines: "2026-12-26 17:39:03 smbd_audit[812]: words"), since then ("" or
/// that moment written the same way). (the whole line, its words)
fn told<'a>(log: &'a str, who: &str, since: &str) -> Vec<(&'a str, &'a str)> {
    log.lines().filter_map(|l| {
        let (at, rest) = (l.get(..19)?, l.get(20..)?);
        let (name, words) = rest.split_once(": ")?;
        (name.split('[').next() == Some(who) && at >= since).then_some((l, words))
    }).collect()
}

fn as_the_log_writes(t: u64) -> String {
    let mut b = [0u8; 32];
    let n = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(t as libc::time_t), &mut tm);
        libc::strftime(b.as_mut_ptr() as *mut libc::c_char, 32, c"%Y-%m-%d %H:%M:%S".as_ptr(), &tm)
    };
    String::from_utf8_lossy(&b[..n]).into_owned()
}

fn systemctl(args: &[String]) -> ! {
    let o = opts(args);
    let verb = o.words.first().map(String::as_str).unwrap_or(if o.failed { "list-units" } else { "list-units" }).to_string();
    let units: Vec<String> = o.words.iter().skip(1).cloned().collect();
    match verb.as_str() {
        "poweroff" | "reboot" | "halt" | "suspend" | "hibernate" | "hybrid-sleep" | "suspend-then-hibernate" => {
            if o.given.iter().any(|g| g == "firmware-setup") {
                through_logind_args(&["reboot", "--firmware-setup"]);
            }
            through_logind(&verb, args)
        }
        "is-system-running" => {
            if std::path::Path::new("/run/hearth/stopping").exists() {
                println!("stopping");
                exit(1);
            }
            let s = go(&o, json!({"do": "state"}))["state"].as_str().unwrap_or("unknown").to_string();
            if !o.quiet {
                println!("{s}");
            }
            exit(if s == "running" { 0 } else { 1 })
        }
        "start" | "stop" | "restart" | "try-restart" | "condrestart" | "reload" | "reload-or-restart" | "reload-or-try-restart" | "try-reload-or-restart" => {
            let v = match verb.as_str() {
                "condrestart" => "try-restart",
                "reload-or-try-restart" | "try-reload-or-restart" => "try-restart",
                v => v,
            };
            let r = go(&o, json!({"do": v, "units": units}));
            if let Some(e) = r["error"].as_str() {
                fail(e, if e.contains("could not be found") { 5 } else { 1 });
            }
            if !o.no_block {
                wait_for(&o, &units, v);
            }
            exit(0)
        }
        "enable" | "disable" | "mask" | "unmask" | "reenable" => {
            let v = if verb == "reenable" { "enable" } else { &verb };
            let r = go(&o, json!({"do": v, "units": units}));
            for l in r["lines"].as_array().into_iter().flatten() {
                if !o.quiet {
                    eprintln!("{}", l.as_str().unwrap_or(""));
                }
            }
            let mut code = 0;
            if let Some(e) = r["error"].as_str() {
                eprintln!("{e}");
                code = 1;
            }
            if o.now && code == 0 {
                let v = if v == "enable" || v == "unmask" { "start" } else { "stop" };
                let r = go(&o, json!({"do": v, "units": units}));
                if let Some(e) = r["error"].as_str() {
                    fail(e, 1);
                }
                if !o.no_block {
                    wait_for(&o, &units, v);
                }
            }
            exit(code)
        }
        "is-active" | "is-failed" => {
            let r = go(&o, json!({"do": "info", "units": units}));
            let mut good = false;
            for i in r["units"].as_array().into_iter().flatten() {
                let a = i["active"].as_str().unwrap_or("unknown");
                if !o.quiet {
                    println!("{a}");
                }
                good |= a == if verb == "is-active" { "active" } else { "failed" };
            }
            exit(if good { 0 } else if verb == "is-active" { 3 } else { 1 })
        }
        "is-enabled" => {
            let r = go(&o, json!({"do": "info", "units": units}));
            let mut good = false;
            for i in r["units"].as_array().into_iter().flatten() {
                let e = i["enabled"].as_str().unwrap_or("");
                if e.is_empty() {
                    if !o.quiet {
                        eprintln!("Failed to get unit file state for {}: No such file or directory", i["id"].as_str().unwrap_or(""));
                    }
                } else if !o.quiet {
                    println!("{e}");
                }
                good |= matches!(e, "enabled" | "static" | "alias" | "indirect" | "generated" | "transient");
            }
            exit(if good { 0 } else { 1 })
        }
        "show" => {
            if units.is_empty() {
                exit(0);
            }
            let r = go(&o, json!({"do": "info", "units": units}));
            for (n, i) in r["units"].as_array().into_iter().flatten().enumerate() {
                if n > 0 {
                    println!();
                }
                show(&o, i);
            }
            exit(0)
        }
        "show-environment" => {
            for (k, v) in go(&o, json!({"do": "env"}))["env"].as_object().into_iter().flatten() {
                println!("{k}={}", v.as_str().unwrap_or(""));
            }
            exit(0)
        }
        "import-environment" | "set-environment" | "unset-environment" => {
            let mut env = serde_json::Map::new();
            for u in &units {
                match (verb.as_str(), u.split_once('=')) {
                    ("import-environment", _) => {
                        if let Ok(v) = std::env::var(u) {
                            env.insert(u.clone(), v.into());
                        }
                    }
                    ("set-environment", Some((k, v))) => {
                        env.insert(k.into(), v.into());
                    }
                    ("unset-environment", _) => {
                        env.insert(u.clone(), Value::Null);
                    }
                    _ => {}
                }
            }
            if verb == "import-environment" && units.is_empty() {
                env.extend(std::env::vars().map(|(k, v)| (k, v.into())));
            }
            go(&o, json!({"do": "set-env", "env": env}));
            exit(0)
        }
        // What Hearth's Game cores asks: the PC's services on some cores, for now. Nothing else can be set this way, and it says so.
        "set-property" => {
            let (unit, sets) = match units.split_first() {
                Some((u, s)) if !s.is_empty() => (u.as_str(), s),
                _ => fail("set-property needs a unit and what to set", 1),
            };
            if unit != "system.slice" || !o.given.iter().any(|a| a == "--runtime") {
                fail("Hearth's service manager only sets system.slice's AllowedCPUs, until the next restart (--runtime)", 1);
            }
            for s in sets {
                let Some(list) = s.strip_prefix("AllowedCPUs=") else { fail(&format!("{s}: only AllowedCPUs can be set"), 1) };
                let r = go(&o, json!({"do": "cores", "list": list}));
                if let Some(e) = r["error"].as_str() {
                    fail(e, 1);
                }
            }
            exit(0)
        }
        "daemon-reload" | "daemon-reexec" => {
            let r = go(&o, json!({"do": "reload-files"}));
            if let Some(e) = r["error"].as_str() {
                fail(e, 1);
            }
            exit(0)
        }
        "reset-failed" => {
            let r = go(&o, json!({"do": "reset-failed", "units": units}));
            if let Some(e) = r["error"].as_str() {
                fail(e, 1);
            }
            exit(0)
        }
        "kill" => {
            let r = go(&o, json!({"do": "kill", "units": units, "signal": o.signal}));
            if let Some(e) = r["error"].as_str() {
                fail(e, 1);
            }
            exit(0)
        }
        "cat" => {
            let r = go(&o, json!({"do": "info", "units": units}));
            let mut code = 0;
            for i in r["units"].as_array().into_iter().flatten() {
                let p = i["path"].as_str().unwrap_or("");
                match std::fs::read_to_string(p) {
                    Ok(t) => println!("# {p}\n{t}"),
                    Err(_) => {
                        eprintln!("No files found for {}.", i["id"].as_str().unwrap_or(""));
                        code = 1;
                    }
                }
            }
            exit(code)
        }
        "status" => {
            let r = go(&o, json!({"do": "info", "units": units}));
            let mut code = 0;
            for i in r["units"].as_array().into_iter().flatten() {
                let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
                if s("load") == "not-found" {
                    eprintln!("Unit {} could not be found.", s("id"));
                    code = 4;
                    continue;
                }
                println!("● {} - {}", s("id"), s("description"));
                println!("     Loaded: {} ({}; {})", s("load"), s("path"), s("enabled"));
                println!("     Active: {} ({}) since {}{}", s("active"), s("sub"), stamp(i["since"].as_u64().unwrap_or(0)), if s("why").is_empty() { String::new() } else { format!(" ({})", s("why")) });
                if i["pid"] != json!(0) {
                    println!("   Main PID: {}", i["pid"]);
                }
                println!();
                for l in last_lines(&log_of(o.user, &s("id")), 10) {
                    println!("{l}");
                }
                if s("active") != "active" {
                    code = 3;
                }
            }
            exit(code)
        }
        "list-units" => {
            let r = go(&o, json!({"do": "units"}));
            let kinds = |id: &str| o.kinds.is_empty() || o.kinds.iter().any(|k| id.ends_with(&format!(".{k}")));
            let rows: Vec<&Value> = r["units"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|i| {
                    let (id, a, sub, load) = (i["id"].as_str().unwrap_or(""), i["active"].as_str().unwrap_or(""), i["sub"].as_str().unwrap_or(""), i["load"].as_str().unwrap_or(""));
                    kinds(id) && (!o.failed || a == "failed") && (units.is_empty() || units.iter().any(|p| glob(p, id))) && if o.states.is_empty() { o.all || a != "inactive" } else { o.states.iter().any(|s| s == a || s == sub || s == load) }
                })
                .collect();
            if o.json {
                println!("{}", Value::Array(rows.iter().map(|i| json!({"unit": i["id"], "load": i["load"], "active": i["active"], "sub": i["sub"], "description": i["description"]})).collect()));
                exit(0);
            }
            for i in &rows {
                let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
                let dot = if o.plain { "" } else if s("active") == "failed" { "● " } else { "  " };
                println!("{dot}{:<44} {} {} {} {}", s("id"), s("load"), s("active"), s("sub"), s("description"));
            }
            if o.legend {
                println!("\n{} loaded units listed.", rows.len());
            }
            exit(0)
        }
        "list-unit-files" => {
            let r = go(&o, json!({"do": "files"}));
            for f in r["files"].as_array().into_iter().flatten() {
                let (n, e) = (f[0].as_str().unwrap_or(""), f[1].as_str().unwrap_or(""));
                let kind = o.kinds.is_empty() || o.kinds.iter().any(|k| n.ends_with(&format!(".{k}")));
                if kind && (o.states.is_empty() || o.states.iter().any(|s| s == e)) && (units.is_empty() || units.iter().any(|p| glob(p, n))) {
                    println!("{n:<48} {e:<12} {}", if e == "static" { "-" } else { "enabled" });
                }
            }
            exit(0)
        }
        "list-timers" => {
            let r = go(&o, json!({"do": "timers"}));
            let rows: Vec<&Value> = r["timers"].as_array().into_iter().flatten().collect();
            if o.json {
                // systemd's numbers are microseconds
                let us = |v: &Value| v.as_u64().unwrap_or(0) * 1_000_000;
                println!("{}", Value::Array(rows.iter().map(|t| json!({"next": us(&t["next"]), "left": 0, "last": us(&t["last"]), "passed": 0, "unit": t["unit"], "activates": t["activates"]})).collect()));
                exit(0);
            }
            for t in rows {
                println!("{} {} {} {}", stamp(t["next"].as_u64().unwrap_or(0)), stamp(t["last"].as_u64().unwrap_or(0)), t["unit"].as_str().unwrap_or(""), t["activates"].as_str().unwrap_or(""));
            }
            exit(0)
        }
        "--version" | "get-default" => {
            println!("graphical.target");
            exit(0)
        }
        "list-dependencies" | "list-jobs" | "list-sockets" | "preset" | "set-default" => exit(0),
        other => fail(&format!("Unknown command verb {other}."), 1),
    }
}

fn through_logind_args(a: &[&str]) -> ! {
    let e = Command::new("loginctl").args(a).exec();
    fail(&format!("couldn't run loginctl: {e}"), 1)
}

/// Waits for what was asked, as systemctl does, and says when it didn't work.
fn wait_for(o: &Opts, units: &[String], verb: &str) {
    let begun = Instant::now();
    loop {
        let r = go(o, json!({"do": "info", "units": units}));
        let list: Vec<Value> = r["units"].as_array().cloned().unwrap_or_default();
        let moving = list.iter().any(|i| i["moving"] == json!(true));
        if !moving {
            let bad: Vec<&Value> = list.iter().filter(|i| verb != "stop" && (i["active"] == json!("failed") || i["sub"] == json!("auto-restart"))).collect();
            if let Some(b) = bad.first() {
                let id = b["id"].as_str().unwrap_or("");
                fail(&format!("Job for {id} failed ({}).\nSee \"systemctl status {id}\" for why.", b["why"].as_str().unwrap_or("")), 1);
            }
            return;
        }
        if begun.elapsed() > Duration::from_secs(120) {
            fail("It's taking more than two minutes: not waiting any longer.", 1);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// systemd-run [--user] --unit=NAME ... COMMAND
fn systemd_run(args: &[String]) -> ! {
    let mut user = false;
    let mut name = String::new();
    let (mut desc, mut dir, mut who, mut restart) = (None::<String>, String::new(), String::new(), String::new());
    let (mut wait, mut scope, mut quiet, mut oneshot, mut nice) = (false, false, false, false, 0i64);
    let mut after = None::<Duration>;
    let mut env = serde_json::Map::new();
    let mut i = 0;
    let mut prop = |p: &str, env: &mut serde_json::Map<String, Value>| {
        let Some((k, v)) = p.split_once('=') else { return };
        match k {
            "Nice" => nice = v.parse().unwrap_or(0),
            "Restart" => restart = v.into(),
            "Type" => oneshot = v == "oneshot",
            "WorkingDirectory" => dir = v.into(),
            "User" => who = v.into(),
            "Description" => desc = Some(v.into()),
            "Environment" => {
                if let Some((a, b)) = v.split_once('=') {
                    env.insert(a.into(), b.into());
                }
            }
            _ => {}
        }
    };
    while i < args.len() {
        let a = &args[i];
        if !a.starts_with('-') {
            break;
        }
        if a == "--" {
            i += 1;
            break;
        }
        let (k, v) = match a.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        let mut value = || v.clone().unwrap_or_else(|| {
            i += 1;
            args.get(i).cloned().unwrap_or_default()
        });
        match k.as_str() {
            "--user" => user = true,
            "--unit" | "-u" => name = value(),
            "--property" | "-p" => {
                let v = value();
                prop(&v, &mut env);
            }
            "--setenv" | "-E" => {
                let v = value();
                match v.split_once('=') {
                    Some((a, b)) => env.insert(a.into(), b.into()),
                    None => env.insert(v.clone(), std::env::var(&v).unwrap_or_default().into()),
                };
            }
            "--nice" => {
                let v = value();
                prop(&format!("Nice={v}"), &mut env);
            }
            "--uid" => {
                let v = value();
                prop(&format!("User={v}"), &mut env);
            }
            "--working-directory" => {
                let v = value();
                prop(&format!("WorkingDirectory={v}"), &mut env);
            }
            "--description" => {
                let v = value();
                prop(&format!("Description={v}"), &mut env);
            }
            "--slice" | "--gid" | "--service-type" | "--machine" | "--timer-property" => {
                value();
            }
            "--on-active" => {
                let v = value();
                after = Some(hearth_init::units::span(&v).unwrap_or_else(|| fail(&format!("Failed to parse timer value: {v}"), 1)));
            }
            // (never at once instead: that would be the wrong moment)
            "--on-calendar" | "--on-boot" | "--on-startup" | "--on-unit-active" | "--on-unit-inactive" => fail(&format!("Hearth's systemd-run doesn't have {k}: put a .timer file in place"), 1),
            "--same-dir" | "-d" => {
                let d = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
                prop(&format!("WorkingDirectory={d}"), &mut env);
            }
            "--wait" | "--pipe" | "-P" | "--pty" | "-t" => wait = true,
            "--scope" => scope = true,
            "-q" | "--quiet" => quiet = true,
            _ => {}
        }
        i += 1;
    }
    let argv: Vec<String> = args[i.min(args.len())..].to_vec();
    if argv.is_empty() {
        fail("Command line to execute required.", 1);
    }
    if scope || (wait && !user && !root()) {
        // A scope is only a box around a program started here: started here.
        let mut c = Command::new(&argv[0]);
        c.args(&argv[1..]).envs(env.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))));
        fail(&format!("{}: {}", argv[0], c.exec()), 1);
    }
    if name.is_empty() {
        name = format!("run-{}", std::process::id());
    }
    // The program by its full path: the manager's PATH may be another.
    let mut argv = argv;
    if !argv[0].contains('/') {
        if let Some(p) = std::env::var("PATH").unwrap_or_default().split(':').map(|d| PathBuf::from(d).join(&argv[0])).find(|p| p.is_file()) {
            argv[0] = p.display().to_string();
        }
    }
    let r = ask(&socket(user), &json!({"do": "run", "name": name, "argv": argv, "env": env, "description": desc, "dir": dir, "user": who, "restart": restart, "oneshot": oneshot, "nice": nice, "after_ms": after.map(|d| d.as_millis() as u64)}));
    match r {
        Err(e) => fail(&e, 1),
        Ok(v) => {
            if let Some(e) = v["error"].as_str() {
                fail(e, 1);
            }
            if !quiet {
                eprintln!("Running as unit: {}.{}", name.trim_end_matches(".service"), if after.is_some() { "timer" } else { "service" });
            }
        }
    }
    if wait && after.is_none() {
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let Ok(r) = ask(&socket(user), &json!({"do": "info", "units": [name]})) else { exit(1) };
            let i = &r["units"][0];
            if !matches!(i["active"].as_str(), Some("active" | "activating")) || i["sub"] == json!("exited") {
                exit(i["code"].as_i64().unwrap_or(0) as i32);
            }
        }
    }
    exit(0)
}

/// `journalctl --list-boots -o json`: the start that's running, from the kernel's own id and clock.
fn this_start(id: &str, stat: &str, now: u64) -> Value {
    let began = stat.lines().find_map(|l| l.strip_prefix("btime ")).and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0) * 1_000_000;
    json!([{"index": 0, "boot_id": id.trim().replace('-', ""), "first_entry": began, "last_entry": now}])
}

/// The kept lines with this number, since then (seconds).
fn crashed(kept: &str, id: &str, since: u64) -> Vec<Value> {
    let at = |v: &Value| v["__REALTIME_TIMESTAMP"].as_str().and_then(|t| t.parse::<u64>().ok()).unwrap_or(0) / 1_000_000;
    kept.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["MESSAGE_ID"] == id && at(v) >= since).collect()
}

/// How journalctl writes one line, for each -o that's asked for.
fn as_journalctl(how: &str, r: &hearth_log::journal::Rec) -> String {
    let who = if r.pid > 0 { format!("{}[{}]", r.part, r.pid) } else { r.part.clone() };
    #[allow(deprecated)]
    let local = |f: &std::ffi::CStr| {
        let mut b = [0u8; 48];
        let n = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&((r.at / 1000) as libc::time_t), &mut tm);
            libc::strftime(b.as_mut_ptr() as *mut libc::c_char, 48, f.as_ptr(), &tm)
        };
        String::from_utf8_lossy(&b[..n]).into_owned()
    };
    let zone = || { let z = local(c"%z"); if z.len() == 5 { format!("{}:{}", &z[..3], &z[3..]) } else { z } };
    let ms = r.at % 1000;
    let when = match how {
        "cat" => return r.words.clone(),
        "short-unix" => format!("{}.{ms:03}000", r.at / 1000),
        "short-iso" => format!("{}{}", local(c"%Y-%m-%dT%H:%M:%S"), zone()),
        "short-iso-precise" => format!("{}.{ms:03}000{}", local(c"%Y-%m-%dT%H:%M:%S"), zone()),
        "short-precise" => format!("{}.{ms:03}000", local(c"%b %d %H:%M:%S")),
        "short-full" | "with-unit" => local(c"%a %Y-%m-%d %H:%M:%S %Z"),
        h if h.starts_with("json") => {
            return json!({"MESSAGE": r.words, "__REALTIME_TIMESTAMP": (r.at * 1000).to_string(), "PRIORITY": hearth_log::journal::priority(r.level).to_string(), "SYSLOG_IDENTIFIER": r.part,
                "_PID": r.pid.to_string(), "_UID": r.uid.to_string(), "_SYSTEMD_UNIT": format!("{}.service", r.part), "_TRANSPORT": if r.part == "kernel" { "kernel" } else { "syslog" }}).to_string();
        }
        _ => local(c"%b %d %H:%M:%S"),
    };
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    format!("{when} {} {who}: {}", host.trim(), r.words)
}

/// "err", "3", "warning..err": the least serious that's asked for, as a number.
fn priority_of(w: &str) -> Option<u8> {
    let n = |w: &str| ["emerg", "alert", "crit", "err", "warning", "notice", "info", "debug"].iter().position(|x| *x == w || (*x == "err" && w == "error") || (*x == "warning" && w == "warn")).map(|n| n as u8).or_else(|| w.parse().ok().filter(|n| *n < 8));
    match w.split_once("..") {
        Some((a, b)) => Some(n(a)?.max(n(b)?)),
        None => n(w),
    }
}

/// journalctl: the one log (LOGS.md) for whoever may read it: the PC's administrators. What a service printed at this start is also in a plain
/// file of its own (without a time on each line), which everybody may read and which nothing was taken out of: that's what a program
/// asks for that wants its very words (-o cat), and what's left for who can't read the log.
fn journalctl(args: &[String]) -> ! {
    let mut user = false;
    let mut units: Vec<String> = Vec::new();
    let (mut n, mut kernel, mut json_out, mut follow, mut grep) = (None::<usize>, false, false, false, None::<String>);
    let (mut message, mut since) = (None::<String>, 0u64);
    let (mut only, mut field) = (None::<String>, None::<String>);
    let (mut words_only, mut quiet) = (false, false);
    let (mut how, mut start, mut most, mut until) = (String::new(), None::<i64>, None::<u8>, 0u64);
    let base = std::path::Path::new(hearth_log::BASE);
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        let (k, v) = match a.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        if matches!(k, "-b" | "--boot") {
            // ("-b", "-b -1", "--boot=-1": the number may be left out)
            let n = v.clone().or_else(|| it.next_if(|n| n.parse::<i64>().is_ok()).cloned());
            start = Some(n.and_then(|n| n.parse().ok()).unwrap_or(0));
            continue;
        }
        let mut value = || v.clone().or_else(|| it.next().cloned()).unwrap_or_default();
        match k {
            "--list-boots" => {
                let s = hearth_log::journal::starts(base, 50);
                if !s.is_empty() {
                    println!("{}", if args.iter().any(|a| a.ends_with("json")) {
                        Value::Array(s.iter().map(|x| json!({"index": x.index, "boot_id": x.id, "first_entry": x.first * 1000, "last_entry": x.last * 1000})).collect()).to_string()
                    } else {
                        s.iter().map(|x| format!("{:3} {} {}—{}", x.index, x.id, as_the_log_writes(x.first / 1000), as_the_log_writes(x.last / 1000))).collect::<Vec<_>>().join("\n")
                    });
                    exit(0);
                }
                // (who can't read the log knows of this start only)
                let id = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
                let stat = std::fs::read_to_string("/proc/stat").unwrap_or_default();
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
                println!("{}", this_start(&id, &stat, now));
                exit(0);
            }
            _ if a.starts_with("MESSAGE_ID=") => message = Some(a["MESSAGE_ID=".len()..].to_string()),
            "--since" | "-S" => since = since_when(&value(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())),
            "-t" | "--identifier" => only = Some(value()),
            "-F" | "--field" => field = Some(value()),
            "--user" => user = true,
            "-u" | "--unit" => units.push(value()),
            "--user-unit" => {
                user = true;
                units.push(value());
            }
            "-n" | "--lines" => n = value().trim_start_matches('+').parse().ok(),
            "-k" | "--dmesg" => kernel = true,
            "-o" | "--output" => {
                let v = value();
                (json_out, words_only) = (v.starts_with("json"), v == "cat");
                how = v;
            }
            "-q" | "--quiet" => quiet = true,
            "-f" | "--follow" => follow = true,
            "-g" | "--grep" => grep = Some(value().to_lowercase()),
            "-p" | "--priority" => most = priority_of(&value()),
            "--until" | "-U" => until = since_when(&value(), now()),
            "--disk-usage" => {
                println!("Archived and active journals take up {:.1}M in the file system.", hearth_log::keep::pieces(base).iter().filter_map(|x| x.2.metadata().ok()).map(|m| m.len()).sum::<u64>() as f64 / 1048576.0);
                exit(0);
            }
            "--vacuum-size" | "--vacuum-time" => {
                value();
                if k.starts_with("--vacuum") {
                    exit(0);
                }
            }
            _ if a.starts_with("-u") => units.push(a[2..].into()),
            _ if a.starts_with("-n") => n = a[2..].parse().ok(),
            _ if a.starts_with("-b") => start = a[2..].parse().ok(),
            _ => {}
        }
    }
    if let Some(id) = message {
        // Asked for by its number: programs that crashed (hearth-crash keeps them, each person's own). No other kind is kept here.
        let f = format!("/var/lib/hearth/crashes/{}.jsonl", unsafe { libc::getuid() });
        for l in crashed(&std::fs::read_to_string(f).unwrap_or_default(), &id, since) {
            println!("{}", if json_out { l.to_string() } else { l["MESSAGE"].as_str().unwrap_or_default().to_string() });
        }
        exit(0);
    }
    // Samba's list of what changed on the shares isn't in the log (it's people's files, by name): who watches it asks the old way, below.
    let watched = only.as_deref() == Some("smbd_audit");
    let may = std::fs::read_dir(base).is_ok() && !watched && !follow;
    // Very words of this start, asked for by a service's name or of the kernel: from its own file.
    let very = words_only && start.unwrap_or(0) == 0 && since == 0 && most.is_none() && field.is_none() && (kernel || (!units.is_empty() && units.iter().all(|u| log_of(user, u).exists())));
    if may && !very {
        let mut parts: Vec<String> = only.iter().cloned().collect();
        if kernel {
            parts = vec!["kernel".into()];
        }
        let asked = hearth_log::journal::Asked { start, since, until, most, parts, units: units.clone(), uid: user.then(|| unsafe { libc::getuid() }), grep: grep.clone().unwrap_or_default(), lines: n.unwrap_or(200_000) };
        if field.is_some() {
            for p in hearth_log::journal::parts(base, &asked) {
                println!("{p}");
            }
            exit(0);
        }
        let Some(found) = hearth_log::journal::find(base, &asked) else { fail("Data from the specified boot is not available: nothing was kept of that start", 1) };
        if found.is_empty() && !json_out && !quiet {
            println!("-- No entries --");
        }
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for r in &found {
            use std::io::Write;
            if writeln!(out, "{}", as_journalctl(&how, r)).is_err() {
                break;
            }
        }
        drop(out);
        exit(0);
    }
    if !may && !watched && !follow && !user && !quiet {
        eprintln!("Hint: You are currently not seeing messages from other users and the system. This PC's administrators can.");
    }
    if start.unwrap_or(0) != 0 {
        fail("Data from the specified boot is not available: only this PC's administrators can read earlier starts", 1);
    }
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if kernel {
        let out = Command::new("dmesg").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let l: Vec<&str> = out.lines().filter(|l| grep.as_ref().is_none_or(|g| l.to_lowercase().contains(g))).collect();
        for l in &l[l.len().saturating_sub(n.unwrap_or(usize::MAX))..] {
            // ("[    5.140900] words": the very words are what comes after)
            let l = if words_only { l.strip_prefix('[').and_then(|r| r.split_once("] ")).map_or(*l, |x| x.1) } else { l };
            if json_out { println!("{}", json!({"MESSAGE": l, "_TRANSPORT": "kernel", "SYSLOG_IDENTIFIER": "kernel"})) } else { println!("{l}") }
        }
        exit(0);
    }
    if units.is_empty() {
        let dir = log_of(user, "x").parent().map(PathBuf::from).unwrap_or_default();
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "log")).collect();
        all.sort();
        files.extend(all.into_iter().map(|p| (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p)));
    }
    files.extend(units.iter().map(|u| (u.trim_end_matches(".service").to_string(), log_of(user, u))));
    if let Some(o) = &only {
        files.retain(|(n, _)| n == o);
        if files.is_empty() && !user && field.is_none() {
            // Not a service of that name: a program that writes to the system's log (Samba's list of changed files).
            let all: String = ["/run/log/syslog.log.1", "/run/log/syslog.log"].iter().map(|f| String::from_utf8_lossy(&std::fs::read(f).unwrap_or_default()).into_owned()).collect();
            let mut l = told(&all, o, &if since > 0 { as_the_log_writes(since) } else { String::new() });
            l.retain(|(l, _)| grep.as_ref().is_none_or(|g| l.to_lowercase().contains(g)));
            for (line, words) in &l[l.len().saturating_sub(n.unwrap_or(usize::MAX))..] {
                if json_out { println!("{}", json!({"MESSAGE": words, "SYSLOG_IDENTIFIER": o})) } else { println!("{}", if words_only { words } else { line }) }
            }
            if l.is_empty() && !json_out && !quiet {
                println!("-- No entries --");
            }
            exit(0);
        }
    }
    if let Some(f) = &field {
        // which services wrote something (Logs' list of apps)
        for (name, _) in files.iter().filter(|(_, p)| f == "SYSLOG_IDENTIFIER" && p.metadata().is_ok_and(|m| m.len() > 0)) {
            println!("{name}");
        }
        exit(0);
    }
    let mut any = false;
    for (name, p) in &files {
        for l in last_lines(p, n.unwrap_or(1000)).iter().filter(|l| grep.as_ref().is_none_or(|g| l.to_lowercase().contains(g))) {
            any = true;
            if json_out {
                println!("{}", json!({"MESSAGE": l, "_SYSTEMD_UNIT": format!("{name}.service"), "SYSLOG_IDENTIFIER": name}));
            } else if units.len() == 1 {
                println!("{l}");
            } else {
                println!("{name}: {l}");
            }
        }
    }
    if follow {
        if let Some((_, p)) = files.first() {
            let e = Command::new("tail").args(["-n", "0", "-f"]).arg(p).exec();
            fail(&e.to_string(), 1);
        }
    }
    if !any && !json_out && !quiet {
        println!("-- No entries --");
    }
    exit(0)
}

/// runuser, as util-linux's: root runs something as somebody else, no password asked (Hearth's helpers do it to check a password or
/// to show you a notification). `runuser -u NAME [--] PROGRAM...`, or `runuser [-l] [-s SHELL] [NAME] -c "COMMAND"`.
fn runuser(args: &[String]) -> ! {
    let r = match RunUser::read(args) {
        Ok(r) => r,
        Err(e) => fail(&format!("runuser: {e}"), 1),
    };
    if !root() {
        fail("runuser: only root can do this", 1);
    }
    let Some(p) = hearth_init::accounts::lookup(&r.user) else { fail(&format!("runuser: nobody here is called {}", r.user), 1) };
    let shell = r.shell.clone().unwrap_or(if p.shell.is_empty() { "/bin/sh".into() } else { p.shell.clone() });
    let mut c = match (&r.program[..], &r.command) {
        ([prog, rest @ ..], None) => {
            let mut c = Command::new(prog);
            c.args(rest);
            c
        }
        (rest, command) => {
            let mut c = Command::new(&shell);
            if r.login {
                c.arg("-l");
            }
            if let Some(x) = command {
                c.arg("-c").arg(x);
            }
            c.args(rest);
            c
        }
    };
    if r.login {
        let keep = std::env::var("TERM").unwrap_or_default();
        c.env_clear().env("TERM", keep).env("PATH", "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin").current_dir(&p.home);
    }
    if r.login || r.program.is_empty() {
        c.env("HOME", &p.home).env("SHELL", &shell).env("USER", &p.name).env("LOGNAME", &p.name);
    }
    // Their groups, then their group, then them: after that there's no way back to root.
    let groups: Vec<libc::gid_t> = p.groups.iter().map(|g| *g as libc::gid_t).collect();
    let done = unsafe { libc::setgroups(groups.len() as _, groups.as_ptr()) == 0 && libc::setgid(p.gid) == 0 && libc::setuid(p.uid) == 0 };
    if !done {
        fail(&format!("runuser: couldn't become {}: {}", p.name, std::io::Error::last_os_error()), 1);
    }
    let e = c.exec();
    let code = if e.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 };
    fail(&format!("runuser: {e}"), code)
}

#[derive(Default, Debug, PartialEq)]
struct RunUser {
    user: String,
    shell: Option<String>,
    login: bool,
    command: Option<String>,
    program: Vec<String>,
}

impl RunUser {
    fn read(args: &[String]) -> Result<RunUser, String> {
        let mut r = RunUser { user: String::new(), ..Default::default() };
        let mut by_u = false;
        let mut i = 0;
        while i < args.len() {
            let word = args[i].as_str();
            let mut value = |what: &str| {
                i += 1;
                args.get(i).cloned().ok_or(format!("{what} needs a value"))
            };
            match word {
                "-u" | "--user" => (r.user, by_u) = (value("-u")?, true),
                "-c" | "--command" => r.command = Some(value("-c")?),
                "-s" | "--shell" => r.shell = Some(value("-s")?),
                "-l" | "-" | "--login" => r.login = true,
                "--" => {
                    r.program.extend_from_slice(&args[i + 1..]);
                    break;
                }
                a if a.starts_with('-') => return Err(format!("it doesn't know {a}")),
                a if !by_u && r.user.is_empty() => r.user = a.into(),
                _ => {
                    r.program.extend_from_slice(&args[i..]);
                    break;
                }
            }
            i += 1;
        }
        if !by_u && r.user.is_empty() {
            r.user = "root".into();
        }
        if by_u && r.program.is_empty() {
            return Err("nothing to run".into());
        }
        Ok(r)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut name = args.first().and_then(|a| a.rsplit('/').next()).unwrap_or("").to_string();
    let mut rest = args[1..].to_vec();
    if name == "hearth-ctl" && !rest.is_empty() {
        name = rest.remove(0);
    }
    if name == "runuser" {
        runuser(&rest);
    }
    if rest.iter().any(|a| a == "--version") {
        // Programs look for a number here; what they use of it is in this file.
        println!("systemd 257 (hearth-ctl: Hearth's own service manager)");
        exit(0);
    }
    match name.as_str() {
        "systemctl" => systemctl(&rest),
        "systemd-run" => systemd_run(&rest),
        "journalctl" => journalctl(&rest),
        "systemd-cat" => {
            let c: Vec<&String> = rest.iter().skip_while(|a| a.starts_with('-')).collect();
            match c.split_first() {
                Some((p, a)) => fail(&Command::new(p).args(a).exec().to_string(), 1),
                None => exit(0),
            }
        }
        // logind (elogind) runs these once it's time; anyone else's goes to logind first.
        "poweroff" | "reboot" | "halt" | "shutdown" => {
            let how = match name.as_str() {
                "reboot" => "restart",
                "halt" => "halt",
                "shutdown" if rest.iter().any(|a| a == "-r") => "restart",
                _ => "off",
            };
            if root() { power(how) } else { through_logind(if how == "restart" { "reboot" } else { "poweroff" }, &[]) }
        }
        "" | "help" => {
            let names: BTreeMap<&str, &str> = BTreeMap::from([("systemctl", "services"), ("journalctl", "their logs"), ("systemd-run", "a service made on the spot"), ("poweroff, reboot", "the PC")]);
            for (n, w) in names {
                println!("{n:<20} {w}");
            }
        }
        other => fail(&format!("hearth-ctl doesn't do \"{other}\""), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_program_told_the_systems_log_since_then() {
        assert_eq!((since_when("@1700", 9000), since_when("5 min ago", 9000), since_when("2 hours ago", 9000), since_when("1 day ago", 9000), since_when("yesterday", 9000)), (1700, 8700, 1800, 0, 0));
        assert_eq!((since_when("30 sec ago", 9000), since_when("30 seconds ago", 9000), since_when("30 s ago", 9000)), (8970, 8970, 8970));
        let log = "2026-12-26 17:30:00 smbd_audit[8]: Films|unlinkat|ok|a\n2026-12-26 17:39:03 sudo[2]: smbd_audit: no\nbroken\n2026-12-26 17:39:04 smbd_audit: Films|unlinkat|ok|b: c\n";
        assert_eq!(told(log, "smbd_audit", "").len(), 2);
        assert_eq!(told(log, "smbd_audit", "2026-12-26 17:35:00").iter().map(|x| x.1).collect::<Vec<_>>(), vec!["Films|unlinkat|ok|b: c"]);
        assert_eq!(as_the_log_writes(1_000_000_000).len(), 19);
    }

    #[test]
    fn crashed_programs_are_found_by_their_number() {
        let kept = "{\"MESSAGE_ID\":\"aa\",\"__REALTIME_TIMESTAMP\":\"5000000\"}\nbroken\n{\"MESSAGE_ID\":\"aa\",\"__REALTIME_TIMESTAMP\":\"9000000\"}\n";
        assert_eq!((crashed(kept, "aa", 0).len(), crashed(kept, "aa", 6).len(), crashed(kept, "bb", 0).len()), (2, 1, 0));
    }

    #[test]
    fn the_log_is_written_as_journalctl_writes() {
        let r = hearth_log::journal::Rec { at: 1_798_000_000_123, level: hearth_log::Level::Error, part: "wifi".into(), pid: 7, uid: 0, words: "no answer".into() };
        assert_eq!(as_journalctl("cat", &r), "no answer");
        assert!(as_journalctl("short-unix", &r).starts_with("1798000000.123000 ") && as_journalctl("short-unix", &r).ends_with(" wifi[7]: no answer"));
        let v: Value = serde_json::from_str(&as_journalctl("json", &r)).unwrap();
        assert_eq!((v["__REALTIME_TIMESTAMP"].as_str(), v["PRIORITY"].as_str(), v["SYSLOG_IDENTIFIER"].as_str()), (Some("1798000000123000"), Some("3"), Some("wifi")));
        assert!(as_journalctl("short-iso", &r).starts_with("20") && as_journalctl("", &r).contains(" wifi[7]: "));
        assert_eq!((priority_of("err"), priority_of("4"), priority_of("info..warning"), priority_of("x")), (Some(3), Some(4), Some(6), None));
        assert_eq!((since_when("-60min", 10_000), since_when("60 min ago", 10_000), since_when("@77", 9)), (6400, 6400, 77));
    }

    #[test]
    fn logs_know_the_start_that_is_running() {
        let v = this_start("01234567-89ab-cdef-0123-456789abcdef\n", "cpu 1 2\nbtime 1700000000\n", 1_700_000_009_000_000);
        assert_eq!(v, json!([{"index": 0, "boot_id": "0123456789abcdef0123456789abcdef", "first_entry": 1_700_000_000_000_000u64, "last_entry": 1_700_000_009_000_000u64}]));
    }

    #[test]
    fn runuser_reads_what_the_helpers_write() {
        let r = |s: &str| RunUser::read(&s.split(' ').map(String::from).collect::<Vec<_>>());
        let a = r("-u sam -- /usr/sbin/unix_chkpwd sam nullok").unwrap();
        assert_eq!((a.user.as_str(), a.program.join(" ").as_str()), ("sam", "/usr/sbin/unix_chkpwd sam nullok"));
        let a = r("-u sam env -i A=b id -u").unwrap();
        assert_eq!(a.program, ["env", "-i", "A=b", "id", "-u"]);
        let a = r("-l sam -c whoami").unwrap();
        assert!(a.login && a.user == "sam" && a.command.as_deref() == Some("whoami") && a.program.is_empty());
        assert!(r("-u").is_err() && r("-u sam").is_err() && r("--nonsense sam").is_err());
    }
}
