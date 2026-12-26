//! hearth-screen-power: the screens off or back on, on labwc (wlopm) and KWin (its own DPMS). A cooler's little screen
//! stays on unless you chose otherwise (hearth_main_screen.py idle-exempt); if that can't be told, every screen goes off.

use crate::common::{files, run};
use std::path::Path;

fn exempt(what: &str) -> Vec<String> {
    if what != "off" { return Vec::new(); }
    let f = files::shell_dir().join("hearth_main_screen.py");
    run::run(&[Path::new("python3"), &f, Path::new("idle-exempt")], 10.0).map(|d| d.out.split_whitespace().map(String::from).collect()).unwrap_or_default()
}

fn on_kwin() -> bool {
    match std::env::var("HEARTH_WM").unwrap_or_default().as_str() {
        "" => std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().contains("KDE") && run::which("kscreen-doctor").is_some(),
        w => w == "kwin",
    }
}

/// Becomes `cmd`; its exit code is the answer.
fn become_it(cmd: &[&str], env: &[(&str, &str)], quiet: bool) -> i32 {
    let e = run::exec(cmd, env, quiet);
    eprintln!("{}: {e}", cmd[0]);
    127
}

pub fn run(a: &[String]) -> i32 {
    let what = a.first().map(String::as_str).unwrap_or("");
    let kwin = on_kwin();
    if run::which(if kwin { "kscreen-doctor" } else { "wlopm" }).is_none() { return 1; }
    match what {
        "check" => 0,
        "on" | "off" if kwin => {
            let mut cmd: Vec<String> = ["timeout", "10", "kscreen-doctor", "--dpms", what].map(String::from).to_vec();
            let ex = exempt(what);
            let can = || run::run(&["kscreen-doctor", "--help"], 10.0).is_ok_and(|d| (d.out + &d.err).contains("--dpms-excluded"));
            if !ex.is_empty() && can() { for n in ex { cmd.push("--dpms-excluded".into()); cmd.push(n); } }
            let backend = std::env::var("KSCREEN_BACKEND").ok().filter(|b| !b.is_empty()).unwrap_or_else(|| "KWayland".into());
            become_it(&cmd.iter().map(String::as_str).collect::<Vec<_>>(), &[("KSCREEN_BACKEND", &backend)], true)
        }
        "on" => become_it(&["wlopm", "--on", "*"], &[], false),
        "off" => {
            let ex = exempt("off");
            if ex.is_empty() { return become_it(&["wlopm", "--off", "*"], &[], false); }
            let listed = run::run(&["wlopm"], 10.0).map(|d| d.out).unwrap_or_default();
            let mut cmd = vec!["wlopm"];
            for n in listed.lines().filter_map(|l| l.split_whitespace().next()).filter(|n| !ex.iter().any(|e| e == n)) { cmd.extend(["--off", n]); }
            if cmd.len() == 1 { return 0; }
            become_it(&cmd, &[], false)
        }
        _ => { eprintln!("usage: hearth-screen-power on | off | check"); 2 }
    }
}
