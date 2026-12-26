//! hearth-store-units: Hearth's own user services that run one of Mantel's helpers start the Mantel in use, the Hearth
//! Store's copy or the built-in one. Mantel runs it a few seconds after it starts; it never fails and never starts
//! a service that's off.

use crate::common::py::*;
use crate::out;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The service, the helper in Mantel's folder it runs, and its arguments.
const UNITS: [(&str, &str, &str); 11] = [
    ("hearth-ai-share", "hearth-ai-share", "serve"), ("hearth-comfyui", "hearth-home-server", "ai-run comfyui"),
    ("hearth-kokoro", "hearth-home-server", "ai-run kokoro"), ("hearth-voice-studio", "hearth-home-server", "ai-run voicestudio"),
    ("hearth-colibri", "hearth-colibri", "run"), ("hearth-home-server-web", "hearth-home-server-web", ""),
    ("hearth-server-mode-web", "hearth-server-mode", "serve"), ("hearth-vnc", "hearth-vnc", "serve"),
    ("hearth-vaultwarden", "hearth-oss-server", "run vaultwarden"), ("hearth-nextcloud", "hearth-oss-server", "run nextcloud"),
    ("hearth-home-assistant", "hearth-oss-server", "run homeassistant"),
];

/// The service's new ExecStart. ($$ is a plain $ for systemd.) Only the fixed names above are ever put in it.
fn dropin(script: &str, args: &str) -> String {
    let args = if args.is_empty() { String::new() } else { format!(" {args}") };
    format!("# Hearth (hearth-store-units): starts the Mantel in use, the Hearth Store's copy or the built-in one.\n\
             # Made again whenever it differs; deleting this folder goes back to the built-in copy.\n\
             [Service]\nExecStart=\nExecStart=/bin/sh -c 'd=/usr/share/nimbus/desktop/shell; p=$$(/usr/libexec/hearth/hearth-part path mantel \"$$d\" 2>/dev/null) \
             && [ -f \"$$p/{script}\" ] && d=\"$$p\"; exec /usr/bin/python3 \"$$d/{script}\"{args}'\n")
}

pub fn run(args: &[String]) -> i32 {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["show"] => {
            let all: Obj = UNITS.iter().map(|(u, s, a)| (u.to_string(), dropin(s, a).into())).collect();
            out!("{}", crate::common::json::dumps_indent(&Value::from(all), 1, true));
        }
        [] => out!("{}", dumps(&json!({"changed": apply()}))),
        _ => { eprintln!("hearth-store-units [show]"); return 2; }
    }
    0
}
fn apply() -> Vec<&'static str> {
    let dir = env_or("XDG_CONFIG_HOME", || PathBuf::from(home()).join(".config")).join("systemd/user");
    let mut changed = Vec::new();
    for (unit, script, args) in UNITS {
        let (d, text) = (dir.join(format!("{unit}.service.d")), dropin(script, args));
        let path = d.join("hearth-store.conf");
        if std::fs::read(&path).is_ok_and(|b| b == text.as_bytes()) { continue; }
        let new = d.join("hearth-store.conf.new");
        match std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&new, &text)).and_then(|_| std::fs::rename(&new, &path)) {
            Ok(()) => changed.push(unit),
            Err(e) => eprintln!("hearth-store-units: {unit}: {e}"),
        }
    }
    if !changed.is_empty() {
        cmd(&["systemctl", "--user", "daemon-reload"], 30.0);
        // Only one that's running now: try-restart starts nothing that's off.
        for u in &changed { cmd(&["systemctl", "--user", "try-restart", &format!("{u}.service")], 30.0); }
    }
    changed
}
