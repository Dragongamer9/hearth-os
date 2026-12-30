//! hearth-install: puts Hearth on a drive (src/install.rs). Run as root, from the Hearth USB stick.
//!
//!   hearth-install disks       JSON: the drives, what's on them, and how much room is free
//!   hearth-install check       JSON: whether this Hearth can install at all
//!   hearth-install run         the plan as JSON on stdin; "stage: {json}" lines, then "result: {json}" or "error: ..."
//!
//! The plan: {"mode": "whole" | "beside", "disk": "/dev/nvme0n1", "id": the drive's id from `disks` (what was shown to
//! the person), "user": {"name", "full", "password" | "nopassword": true}, "hostname", "timezone",
//! "keyboard": {"layout", "variant"}, "signin": "auto" | "start" | "always", "look": {"name", "mode"},
//! "firmware": false (leaves the PC's own start-up list alone)}

use hearth_init::{install, slots};
use serde_json::{json, Value};

fn main() {
    let did = hearth_init::did::begin("install", &std::env::args().skip(1).collect::<Vec<_>>(), &["disks", "check"], &[]);
    let r: Result<(), String> = match std::env::args().nth(1).as_deref() {
        Some("disks") => {
            println!("{}", install::disks());
            Ok(())
        }
        Some("check") => {
            println!("{}", json!({"fromDisk": slots::our_disk(), "efi": std::path::Path::new("/sys/firmware/efi").is_dir()}));
            Ok(())
        }
        Some("run") => (|| {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).map_err(|e| e.to_string())?;
            let plan: Value = serde_json::from_str(&text).map_err(|_| "the plan can't be read".to_string())?;
            let r = install::run(&plan)?;
            println!("result: {r}");
            Ok(())
        })(),
        _ => Err("hearth-install disks | check | run".into()),
    };
    did.end(&r);
    if let Err(e) = r {
        println!("error: {e}");
        std::process::exit(1);
    }
}
