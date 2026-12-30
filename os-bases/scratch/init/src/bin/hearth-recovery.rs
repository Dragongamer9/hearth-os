//! hearth-recovery: the engine behind Hearth Recovery on this Hearth's USB stick (src/recovery.rs). The Debian edition's commands and
//! answers, for its screen:
//!
//!   scan | health SYS | set-default SYS INDEX [ENTRY] | reset-display SYS [--desktop] [--user NAME] | reset-system SYS | send-logs SYS [NOTE]
//!   update SYS | factory-check SYS | factory-reset SYS MODE | copy-targets [SYS] | copy-home SYS USER PART
//!   wifi-list | wifi-connect SSID [PASSWORD] | net-status | restart [SYS] | poweroff

use hearth_init::recovery as r;
use serde_json::{json, Value};

fn run(a: &[&str]) -> Result<(bool, Value), String> {
    let short = |v| Ok((false, v));
    match a {
        ["scan"] => short(r::scan()),
        ["health", s] => short(r::health(s)?),
        ["set-default", s, i, rest @ ..] => short(r::set_default(s, i.parse().map_err(|_| "which version?")?, rest.first().copied().filter(|w| !w.is_empty()))?),
        ["reset-display", s, rest @ ..] => {
            let user = rest.iter().position(|x| *x == "--user").and_then(|i| rest.get(i + 1)).copied();
            short(r::reset_display(s, rest.contains(&"--desktop"), user)?)
        }
        ["reset-system", s] => short(r::reset_system(s)?),
        ["send-logs", s, note @ ..] => Ok((true, r::send_logs(s, &note.join(" "))?)),
        ["update", s] => Ok((true, r::update(s)?)),
        ["factory-check", s] => short(r::factory_check(s)?),
        ["factory-reset", s, m] => Ok((true, r::factory_reset(s, m)?)),
        ["copy-targets"] => short(r::copy_targets(None)?),
        ["copy-targets", s] => short(r::copy_targets(Some(s))?),
        ["copy-home", s, u, p] => Ok((true, r::copy_home(s, u, p)?)),
        ["wifi-list"] => short(r::wifi_list()),
        ["wifi-connect", n] => short(r::wifi_connect(n, "")?),
        ["wifi-connect", n, p] => short(r::wifi_connect(n, p)?),
        ["net-status"] => short(r::net_status()),
        ["restart", s @ ..] => {
            let next = s.first().and_then(|s| r::start_next(s));
            out(if std::process::Command::new("reboot").status().is_ok_and(|s| s.success()) { Ok(()) } else { Err("it can't restart: hold the power button") })?;
            short(json!({"ok": true, "bootNext": next}))
        }
        ["poweroff"] => {
            out(if std::process::Command::new("poweroff").status().is_ok_and(|s| s.success()) { Ok(()) } else { Err("it can't turn off: hold the power button") })?;
            short(json!({"ok": true}))
        }
        _ => Err("usage: hearth-recovery scan | health SYS | set-default SYS INDEX [ENTRY] | reset-display SYS [--desktop] | reset-system SYS | send-logs SYS [NOTE] | update SYS | factory-check SYS | factory-reset SYS MODE | copy-targets [SYS] | copy-home SYS USER PART | wifi-list | wifi-connect SSID [PASSWORD] | net-status | restart [SYS] | poweroff".into()),
    }
}

fn out(r: Result<(), &str>) -> Result<(), String> {
    r.map_err(str::to_string)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let did = hearth_init::did::begin("recovery", &args, &["scan", "health", "factory-check", "copy-targets", "wifi-list", "net-status"], &["set-default", "update"]);
    let r = run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    did.end(&r);
    match r {
        Ok((long, v)) => println!("{}{v}", if long { "result: " } else { "" }),
        Err(e) => {
            println!("error: {e}");
            std::process::exit(1);
        }
    }
}
