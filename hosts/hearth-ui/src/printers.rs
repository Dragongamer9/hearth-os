//! Your 3D printers, the same in every app (docs/PRINTERS.md): Settings › Hearth › 3D printers, Hearth Forge's "Send it
//! to" and Hearth Layout's Live block. The work is done by one helper, Mantel's `hearth_printers.py` (finding,
//! pairing, live state, pause/resume/cancel/light, slicing with OrcaSlicer, upload and start); each app carries a copy
//! of it (built in here, written to ~/.local/share/hearth/printers when it differs), so a printer works whichever app
//! you have. Everything it says is read live: nothing here is kept or guessed (red flag 18).
//!
//! The check code goes to the helper on its stdin only, which keeps it in the system's password store; it's never on a
//! command line, in a file or in a log.

use serde_json::{json, Value};
use std::future::Future;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const HELPER: &str = include_str!("../../linux/desktop/shell/hearth_printers.py");
const SETTINGS_IO: &str = include_str!("../../linux/desktop/shell/hearth_settings_io.py");

/// The OrcaSlicer page in the Hearth Store (Flathub's own app, which the person Gets: red flag 15).
pub const ORCA_STORE: &str = "flatpak:com.orcaslicer.OrcaSlicer";

pub fn dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".local/share")).join("hearth/printers")
}

/// The helper, written next to the settings helper it uses (only when it changed: atomic, by rename).
pub fn helper() -> PathBuf {
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    for (name, text) in [("hearth_printers.py", HELPER), ("hearth_settings_io.py", SETTINGS_IO)] {
        let p = d.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(text) {
            let tmp = d.join(format!(".{name}.tmp"));
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
    d.join("hearth_printers.py")
}

pub fn argv(args: &[&str]) -> Vec<String> {
    let mut v = vec!["python3".to_string(), helper().to_string_lossy().to_string()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

/// Runs the helper (on this PC) and gives its JSON answer; a helper that couldn't run says so in plain words.
pub fn blocking(args: &[&str], input: Option<&str>) -> Value {
    let a = argv(args);
    let child = Command::new(&a[0]).args(&a[1..]).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return json!({"ok": false, "why": "no-python", "error": format!("Hearth's printer helper couldn't start ({e}): is python3 on this PC?")}),
    };
    if let (Some(text), Some(mut i)) = (input, child.stdin.take()) {
        let _ = i.write_all(text.as_bytes());
    }
    match child.wait_with_output() {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);
            s.lines().rev().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).unwrap_or_else(|| {
                let e = String::from_utf8_lossy(&o.stderr);
                json!({"ok": false, "why": "helper", "error": format!("Hearth's printer helper stopped: {}", e.trim().lines().last().unwrap_or("no reason given"))})
            })
        }
        Err(e) => json!({"ok": false, "why": "helper", "error": format!("Hearth's printer helper stopped ({e}).")}),
    }
}

/// The same off the window's thread.
pub fn call(args: Vec<String>, input: Option<String>) -> impl Future<Output = Value> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("hearth-printers".into()).spawn(move || {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        let _ = tx.send(blocking(&a, input.as_deref()));
    });
    async move { rx.await.unwrap_or_else(|_| json!({"ok": false, "why": "helper", "error": "It stopped."})) }
}

pub fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

// ------------------------------------------------------------------ in words, in US units

/// A temperature the printer gives in °C, the US way first: "428 °F (220 °C)".
pub fn temp(c: Option<f64>) -> String {
    match c {
        Some(c) => format!("{} °F ({} °C)", (c * 9.0 / 5.0 + 32.0).round() as i64, c.round() as i64),
        None => "—".into(),
    }
}

/// Seconds as "1 h 48 min" / "12 min" / "less than a minute".
pub fn duration(secs: Option<i64>) -> String {
    match secs {
        None => "—".into(),
        Some(s) if s < 60 => "less than a minute".into(),
        Some(s) => {
            let (h, m) = (s / 3600, (s % 3600 + 30) / 60);
            let (h, m) = if m == 60 { (h + 1, 0) } else { (h, m) };
            match (h, m) {
                (0, m) => format!("{m} min"),
                (h, 0) => format!("{h} h"),
                (h, m) => format!("{h} h {m} min"),
            }
        }
    }
}

/// A size in inches: "2.0 × 1.0 × 0.5 in".
pub fn inches(v: &Value) -> String {
    match v.as_array() {
        Some(a) if a.len() == 3 => format!("{} in", a.iter().map(|x| format!("{:.1}", x.as_f64().unwrap_or(0.0))).collect::<Vec<_>>().join(" × ")),
        _ => "—".into(),
    }
}

fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}
fn i(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(Value::as_i64)
}

/// One line for a printer's live state, as the helper read it just now.
pub fn line(s: &Value) -> String {
    if s.get("ok").and_then(Value::as_bool) != Some(true) {
        return s.get("error").and_then(Value::as_str).unwrap_or("Couldn't read the printer.").to_string();
    }
    let word = s.get("stateText").and_then(Value::as_str).unwrap_or("").to_string();
    match s.get("state").and_then(Value::as_str).unwrap_or("") {
        "printing" | "paused" | "heating" => {
            let mut parts = vec![format!("{word} {}%", f(s, "progress").map(|p| format!("{p:.0}")).unwrap_or_else(|| "—".into()))];
            if let (Some(l), Some(n)) = (i(s, "layer"), i(s, "layers")) {
                if n > 0 {
                    parts.push(format!("layer {l} of {n}"));
                }
            }
            if let Some(left) = i(s, "left") {
                parts.push(format!("{} left", duration(Some(left))));
            }
            parts.join(" · ")
        }
        "unknown" => word,
        _ => format!("{word} · nozzle {} · bed {}", temp(f(s, "nozzle")), temp(f(s, "bed"))),
    }
}

/// Is the printer doing a job (Pause/Resume/Cancel make sense)?
pub fn busy(s: &Value) -> bool {
    matches!(s.get("state").and_then(Value::as_str), Some("printing" | "paused" | "heating"))
}

/// The summary shown before Print (time, filament, size in inches, which printer).
pub fn summary(s: &Value) -> Vec<(String, String)> {
    let mut out = vec![("Printer".to_string(), s.get("printerName").and_then(Value::as_str).unwrap_or("").to_string())];
    out.push(("Time".into(), duration(i(s, "time"))));
    let fil = match (f(s, "ounces"), f(s, "grams"), f(s, "feet")) {
        (Some(oz), Some(g), Some(ft)) => format!("{oz:.2} oz ({g:.0} g) · {ft:.1} ft of {}", s.get("filament").and_then(Value::as_str).unwrap_or("filament")),
        (Some(oz), Some(g), None) => format!("{oz:.2} oz ({g:.0} g) of {}", s.get("filament").and_then(Value::as_str).unwrap_or("filament")),
        _ => "OrcaSlicer didn't say".into(),
    };
    out.push(("Filament".into(), fil));
    let fits = match s.get("fits").and_then(Value::as_bool) {
        Some(true) => format!(" · fits the {} bed", inches(&s["bedIn"]).replace(" in", "")),
        Some(false) => " · too big for the bed".into(),
        None => String::new(),
    };
    out.push(("Size".into(), format!("{}{fits}", inches(&s["sizeIn"]))));
    out.push(("Quality".into(), s.get("quality").and_then(Value::as_str).unwrap_or("").to_string()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_units_where_the_printer_gives_metric() {
        assert_eq!(temp(Some(220.0)), "428 °F (220 °C)");
        assert_eq!(temp(Some(60.0)), "140 °F (60 °C)");
        assert_eq!(temp(None), "—");
        assert_eq!(duration(Some(6480)), "1 h 48 min");
        assert_eq!(duration(Some(3599)), "1 h");
        assert_eq!(duration(Some(600)), "10 min");
        assert_eq!(inches(&json!([2.0, 1.0, 0.5])), "2.0 × 1.0 × 0.5 in");
    }

    #[test]
    fn a_live_line_says_what_the_printer_said() {
        let s = json!({"ok": true, "state": "printing", "stateText": "Printing", "progress": 62.0, "layer": 124, "layers": 200, "left": 6480});
        assert_eq!(line(&s), "Printing 62% · layer 124 of 200 · 1 h 48 min left");
        assert!(busy(&s));
        let off = json!({"ok": false, "why": "off", "error": "The printer doesn't answer at 192.168.1.50."});
        assert_eq!(line(&off), "The printer doesn't answer at 192.168.1.50.");
        assert!(!busy(&off));
        let idle = json!({"ok": true, "state": "idle", "stateText": "Ready", "nozzle": 24.0, "bed": 23.0});
        assert_eq!(line(&idle), "Ready · nozzle 75 °F (24 °C) · bed 73 °F (23 °C)");
    }

    #[test]
    fn the_summary_before_print() {
        let s = json!({"printerName": "Adventurer 5M", "time": 4350, "grams": 13.62, "ounces": 0.48, "feet": 15.0, "filament": "Flashforge PLA Basic",
                       "sizeIn": [2.0, 1.0, 0.5], "bedIn": [8.66, 8.66, 8.66], "fits": true, "quality": "0.20mm Standard"});
        let v = summary(&s);
        assert_eq!(v[1].1, "1 h 13 min");
        assert_eq!(v[2].1, "0.48 oz (14 g) · 15.0 ft of Flashforge PLA Basic");
        assert_eq!(v[3].1, "2.0 × 1.0 × 0.5 in · fits the 8.7 × 8.7 × 8.7 bed");
    }

    #[test]
    fn the_helper_is_written_where_every_app_finds_it() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_DATA_HOME", d.path());
        let h = helper();
        assert!(h.ends_with("hearth/printers/hearth_printers.py"));
        assert!(h.with_file_name("hearth_settings_io.py").exists(), "it imports the settings helper next to it");
        assert_eq!(argv(&["list"])[2], "list");
        std::env::remove_var("XDG_DATA_HOME");
    }
}
