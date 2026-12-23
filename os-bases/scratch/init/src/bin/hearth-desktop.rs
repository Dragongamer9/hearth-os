//! hearth-desktop: the desktop on a normal start. Finds the graphics card, starts seatd and Firehold (with Mantel)
//! on it with the card's own driver, and keeps it there. A service of hearth-init's.
//!
//! It never leaves the PC without a way in: if the card's driver doesn't bring the desktop up it tries again in
//! software, and if that doesn't either it stops and says why (the text prompt stays).

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use hearth_init::graphics;

fn say(text: &str) {
    println!("[hearth-desktop] {text}");
}

fn main() {
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    // The build machines' checks start Firehold themselves (hearth-init's checks).
    if cmdline.split_whitespace().any(|w| w.starts_with("hearth.test")) {
        say("a test start: hearth-init's checks show the desktop");
        return;
    }
    if !std::path::Path::new("/bin/firehold-comp").exists() {
        say("Firehold isn't in this system: no desktop");
        return;
    }
    // udev has looked at every part, and the drivers are in.
    let _ = Command::new("/bin/hearth-devices").arg("wait").status();
    // A card's driver takes a moment after it's loaded (Nvidia's loads its firmware first): wait for one, up to
    // 20 seconds, before settling for the firmware's screen.
    let begun = Instant::now();
    let card = loop {
        let cards = graphics::cards();
        match graphics::pick(&cards) {
            Some((name, driver)) if !graphics::firmware_screen(driver) && !driver.is_empty() => break Some((name.clone(), driver.clone())),
            other if begun.elapsed() > Duration::from_secs(20) => break other.cloned(),
            _ => std::thread::sleep(Duration::from_millis(250)),
        }
    };
    let Some((name, driver)) = card else {
        say("no screen here (no graphics card and no firmware screen): no desktop");
        return;
    };
    let mut draw = graphics::draw_with(&driver);
    // "Safe graphics" in the start menu (hearth-boot)
    if cmdline.split_whitespace().any(|w| w == "hearth.safe=1") {
        draw = graphics::software();
    }
    say(&format!("the screen is {name} (driver: {}), drawing {}", if driver.is_empty() { "none" } else { &driver }, draw.words));
    let runtime = "/run/user/1000";
    graphics::prepare(runtime);
    let _ = std::fs::create_dir_all("/run/log");
    let seatd = Command::new("/bin/seatd").args(["-u", "hearth", "-g", "hearth"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    if let Err(e) = &seatd {
        say(&format!("couldn't start seatd (it hands the screen and the keyboard to the desktop): {e}"));
        return;
    }
    std::thread::sleep(Duration::from_millis(500));
    // The message bus and sound, as you, before the desktop. They stay for as long as this does.
    let (_helpers, said) = graphics::session_helpers(runtime);
    for l in said {
        say(&l);
    }
    let autostart = if std::path::Path::new("/bin/hearth-mantel").exists() { "exec /bin/hearth-mantel session" } else { "exec /bin/hearth-hello" };
    let mut quick = 0;
    loop {
        graphics::prepare(runtime);
        let log = std::fs::File::create("/run/log/firehold.log");
        let mut c = graphics::desktop(&draw, autostart, runtime);
        match log.and_then(|f| Ok((f.try_clone()?, f))) {
            Ok((out, err)) => {
                c.stdout(Stdio::from(out)).stderr(Stdio::from(err));
            }
            Err(_) => {
                c.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        let started = Instant::now();
        let ended = match c.spawn() {
            Ok(mut child) => {
                // Up for 15 seconds: it's on the screen, so this start counts (hearth-init keeps an update then).
                let pid = child.id();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(15));
                    if std::path::Path::new(&format!("/proc/{pid}/exe")).exists() {
                        let _ = std::fs::create_dir_all("/run/hearth");
                        let _ = std::fs::write("/run/hearth/started-ok", "desktop\n");
                    }
                });
                child.wait().map(|s| s.to_string()).unwrap_or_else(|e| e.to_string())
            }
            Err(e) => format!("couldn't start: {e}"),
        };
        if started.elapsed() < Duration::from_secs(20) {
            // It didn't stay up. The last lines of its log say why.
            let text = std::fs::read_to_string("/run/log/firehold.log").unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            for l in lines.iter().skip(lines.len().saturating_sub(8)) {
                say(&format!("  {l}"));
            }
            if !draw.software {
                say(&format!("the desktop didn't come up {} ({ended}): trying in software", draw.words));
                draw = graphics::software();
                continue;
            }
            quick += 1;
            if quick >= 3 {
                say(&format!("the desktop didn't come up in software either ({ended}): stopped; the text prompt is still there (Firehold's log: /run/log/firehold.log)"));
                return;
            }
        } else {
            quick = 0;
            say(&format!("the desktop ended ({ended}): starting it again"));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
