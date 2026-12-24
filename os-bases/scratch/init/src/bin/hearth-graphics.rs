//! hearth-graphics: which driver draws for an Nvidia card (gpu.rs), and changing it. It counts from the next start.
//!
//!   hearth-graphics             what's used now, and why (JSON: /run/hearth/graphics.json, with what's remembered)
//!   hearth-graphics again       tries Nvidia's own driver again at the next start
//!   hearth-graphics open        uses the open driver (nouveau) from the next start
//!   hearth-graphics tell        in the session: says on the desktop when Nvidia's driver was left out, with a button to try it again

use std::path::Path;
use std::process::Command;

use hearth_init::gpu::{self, Kept};

fn save(open: bool) -> i32 {
    let f = Path::new(gpu::KEPT);
    let k = Kept { open, version: Kept::read(f).version, ..Default::default() };
    match k.write(f) {
        Ok(()) => {
            println!("{}", if open { "The open driver is used from the next start." } else { "Nvidia's own driver is tried again at the next start." });
            0
        }
        Err(e) => {
            eprintln!("hearth-graphics: couldn't write that down: {e}");
            1
        }
    }
}

fn notify(args: &[&str]) -> Option<String> {
    let o = Command::new("notify-send").args(["-a", "Hearth", "-i", "video-display"]).args(args).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn tell() -> i32 {
    let n = gpu::current();
    let why = n["why"].as_str().unwrap_or("");
    let k = Kept::read(Path::new(gpu::KEPT));
    if n["driver"] != "nouveau" || why.is_empty() || k.open {
        return 0;
    }
    let card = n["card"].as_str().unwrap_or("Your graphics card");
    let body = format!("{card}: Nvidia's own driver isn't used because {why}. The open driver draws instead: games can be slower.");
    // Mantel may still be starting: until something shows notifications.
    for _ in 0..60 {
        if let Some(answer) = notify(&["-A", "again=Try Nvidia's driver again", "Your graphics card uses the open driver", &body]) {
            if answer == "again" {
                let ok = Command::new("pkexec").args(["/bin/hearth-graphics", "again"]).status().is_ok_and(|s| s.success());
                let (title, text) = if ok { ("Nvidia's driver is tried again next time", "Restart when it suits you. If it doesn't work, Hearth goes back to the open driver by itself.") } else { ("Nothing was changed", "It needs an administrator's password.") };
                notify(&[title, text]);
            }
            return 0;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    1
}

fn main() {
    std::process::exit(match std::env::args().nth(1).as_deref() {
        None | Some("status") => {
            let k = Kept::read(Path::new(gpu::KEPT));
            println!("{}", serde_json::json!({"now": gpu::current(), "failed": k.failed, "trying": k.trying, "open": k.open, "why": k.why}));
            0
        }
        Some("again") => save(false),
        Some("open") => save(true),
        Some("tell") => tell(),
        Some(o) => {
            eprintln!("hearth-graphics: I don't know '{o}' (status, again, open, tell)");
            2
        }
    });
}
