//! hearth-kbd-lights: the keyboard's lights follow Hearth's accent colour. Off unless you turned it on in Settings.

use crate::common::{files, json::dumps, out::fail, py_round, run};
use crate::out;
use serde_json::json;
use std::path::PathBuf;

const USAGE: &str = include_str!("kbd_lights.txt");
const OPENRGB_S: f64 = 25.0;

/// The switch in Mantel's settings, only read: anything but a readable true is off.
fn switched_on() -> bool {
    let f = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into())).join(".local/share/nimbus/desktop.json");
    std::fs::read(f).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|v| v["kbdLights"] == json!(true))
}

struct Led { name: String, path: PathBuf, index: Vec<String>, max: i64 }
impl Led { fn writable(&self) -> bool { files::access(&self.path, libc::W_OK) } }

fn kernel_leds() -> Vec<Led> {
    let dir = PathBuf::from(std::env::var_os("HEARTH_LEDS_DIR").unwrap_or_else(|| "/sys/class/leds".into()));
    let mut names: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("kbd_backlight") && !n.starts_with('.')).collect();
    names.sort();
    names.into_iter().filter_map(|name| {
        let d = dir.join(&name);
        let path = d.join("multi_intensity");
        if !path.is_file() { return None; }
        let index = files::read(d.join("multi_index")).unwrap_or_else(|| "red green blue".into()).split_whitespace().map(String::from).collect();
        let max = files::read(d.join("max_brightness")).and_then(|t| t.parse().ok()).unwrap_or(255i64).max(1);
        Some(Led { name, path, index, max })
    }).collect()
}

/// The numbers of the devices OpenRGB lists as a Keyboard ("0: Name", then "  Type: Keyboard").
fn openrgb_keyboards(text: &str) -> Vec<u32> {
    let (mut found, mut cur) = (Vec::new(), None);
    for l in text.lines() {
        let digits = l.bytes().take_while(u8::is_ascii_digit).count();
        let mut after = l[digits..].chars();
        if digits > 0 && after.next() == Some(':') && after.next().is_some_and(char::is_whitespace) { cur = l[..digits].parse().ok(); continue; }
        let Some(kind) = l.trim_start().strip_prefix("Type:").filter(|_| l.starts_with(char::is_whitespace)) else { continue };
        if let Some(n) = cur.filter(|n| kind.trim().eq_ignore_ascii_case("keyboard") && !found.contains(n)) { found.push(n); }
    }
    found
}

/// multi_intensity's numbers for "#rrggbb", in the order the light names its colours (others 0).
fn intensities(rgb: &str, index: &[String], max: i64) -> Vec<i64> {
    let c = |i: usize| i64::from_str_radix(&rgb[i..i + 2], 16).unwrap_or(0);
    index.iter().map(|n| match n.as_str() { "red" => c(1), "green" => c(3), "blue" => c(5), _ => 0 })
        .map(|v| py_round((v * max) as f64 / 255.0)).collect()
}

fn apply(color: &str) {
    let hex = color.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    if !hex { fail("error: a colour looks like #1a9fff"); }
    if !switched_on() { out!("{}", dumps(&json!({"ok": true, "skipped": "off", "wrote": 0}))); return; }
    let color = color.to_lowercase();
    if let Some(rgb) = run::which("openrgb").map(|p| p.to_string_lossy().into_owned()) {
        let listed = match run::run(&[&rgb, "--list-devices"], OPENRGB_S) { Ok(d) => d.out, Err(e) => fail(&format!("error: OpenRGB did not answer ({e})")) };
        let kbs = openrgb_keyboards(&listed);
        let done = kbs.iter().filter(|n| run::run(&[rgb.as_str(), "--device", &n.to_string(), "--mode", "static", "--color", &color[1..]], OPENRGB_S).is_ok_and(|d| d.ok())).count();
        if !kbs.is_empty() { out!("{}", dumps(&json!({"ok": done > 0, "way": "openrgb", "wrote": done}))); return; }
    }
    let leds = kernel_leds();
    if leds.is_empty() { fail("error: no keyboard with coloured lights was found (OpenRGB or the kernel's multicolour LEDs)"); }
    let wrote = leds.iter().filter(|l| {
        let line = intensities(&color, &l.index, l.max).iter().map(i64::to_string).collect::<Vec<_>>().join(" ") + "\n";
        std::fs::write(&l.path, line).is_ok()
    }).count();
    if wrote == 0 { fail("error: the keyboard's lights can't be changed by this account (multi_intensity)"); }
    out!("{}", dumps(&json!({"ok": true, "way": "kernel", "wrote": wrote})));
}

pub fn run(a: &[String]) -> i32 {
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["status", ..] => {
            let leds = kernel_leds();
            let rgb = run::which("openrgb").is_some();
            let way = if rgb { "openrgb" } else if !leds.is_empty() { "kernel" } else { "none" };
            out!("{}", dumps(&json!({"on": switched_on(), "way": way, "openrgb": rgb,
                "leds": leds.iter().map(|l| json!({"name": l.name, "writable": l.writable()})).collect::<Vec<_>>()})));
            0
        }
        ["apply", c] => { apply(c); 0 }
        _ => { eprintln!("{}", USAGE.trim()); 1 }
    }
}
