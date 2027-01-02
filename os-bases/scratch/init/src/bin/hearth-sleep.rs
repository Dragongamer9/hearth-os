//! hearth-sleep: what's done around every sleep, and sleeping without the session's logind.
//!
//!   hearth-sleep pre|post [WHAT]          before and after: logind runs it (/usr/lib/elogind/system-sleep/hearth)
//!   hearth-sleep now [--wake SECONDS]     sleeps now, with the same around it; --wake sets the PC's clock to wake it (the
//!                                         tests do)

use hearth_init::{files, hardware, modules, touch, watchdog};
use hearth_log::Level;

/// In the one log; and on the terminal when it was typed (what it prints otherwise goes to logind's own output, which is in the log too).
fn say(level: Level, text: &str) {
    hearth_log::say("sleep", level, text);
    if std::env::args().nth(1).as_deref() == Some("now") {
        println!("[hearth-sleep] {text}");
    }
}

fn read(p: &str) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// What the graphics card lends the PC (../../../memory) is given back first: programs are stopped before the kernel is done with memory, and
/// the one that answers for it is a program. False: there's no room for it, and the PC mustn't sleep.
fn lent_back() -> bool {
    !std::path::Path::new("/run/brackhorn/memory/card.json").exists() || std::process::Command::new("/bin/brackhorn-memory").arg("sleep").stdout(std::process::Stdio::null()).status().map_or(true, |s| s.success())
}

fn before() -> bool {
    if !lent_back() {
        say(Level::Error, "not going to sleep: what the graphics card lends the PC doesn't fit anywhere else");
        return false;
    }
    let _ = std::fs::create_dir_all("/run/hearth");
    hardware::State::system().save_lights();
    watchdog::asleep(true);
    say(Level::Info, "going to sleep");
    unsafe { libc::sync() };
    true
}

fn after() {
    let _ = std::fs::remove_file("/run/brackhorn/memory/asleep");
    // When it last woke up, for the power button's handlers: the press that woke it isn't a new one (hearth-buttons).
    let up = read("/proc/uptime").split_whitespace().next().unwrap_or("0").to_string();
    let _ = std::fs::write("/run/hearth-resumed.tmp", format!("{up}\n")).and_then(|()| std::fs::rename("/run/hearth-resumed.tmp", "/run/hearth-resumed"));
    watchdog::asleep(false);
    say(Level::Info, &format!("woke up (the last sleep's deepest part: {} ms)", read("/sys/power/suspend_stats/last_hw_sleep").parse::<u64>().unwrap_or(0) / 1000));
    // Anything plugged in, taken out or gone while asleep: its driver, and the battery and screens looked at again.
    if let Some(ix) = modules::Index::load() {
        let r = modules::coldplug(&ix);
        if !r.loaded.is_empty() {
            say(Level::Info, &format!("loaded {}", r.loaded.join(", ")));
        }
    }
    for l in touch::start_again(std::path::Path::new("/"), false) {
        say(Level::Info, &format!("touchscreen: {l}"));
    }
    let _ = std::process::Command::new("/bin/udevadm").args(["trigger", "--action=change", "--subsystem-match=power_supply", "--subsystem-match=drm"]).status();
}

fn sleep(wake: Option<u64>) -> i32 {
    if !read("/sys/power/state").split_whitespace().any(|w| w == "mem") {
        eprintln!("hearth-sleep: this PC can't sleep");
        return 1;
    }
    if !before() {
        return 1;
    }
    if let Some(s) = wake {
        let _ = std::fs::write("/sys/class/rtc/rtc0/wakealarm", "0");
        if let Err(e) = std::fs::write("/sys/class/rtc/rtc0/wakealarm", format!("+{s}")) {
            eprintln!("hearth-sleep: the clock can't wake this PC ({e}): not sleeping");
            after();
            return 1;
        }
    }
    let t = files::since_start_ms();
    let r = std::fs::write("/sys/power/state", "mem");
    let took = files::since_start_ms() - t;
    after();
    match r {
        Ok(()) => {
            say(Level::Info, &format!("SLEPT {took} ms ({})", read("/sys/power/mem_sleep")));
            0
        }
        Err(e) => {
            say(Level::Error, &format!("couldn't sleep: {e} ({} {})", read("/sys/power/suspend_stats/last_failed_step"), read("/sys/power/suspend_stats/last_failed_dev")));
            1
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        // (an error: logind doesn't put the PC to sleep, sleep.conf's AllowSuspendInterrupts)
        Some("pre") => !before() as i32,
        Some("post") => {
            after();
            0
        }
        Some("now") => sleep(args.iter().position(|a| a == "--wake").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok())),
        _ => {
            eprintln!("hearth-sleep now [--wake SECONDS] | pre | post");
            2
        }
    };
    std::process::exit(code);
}
