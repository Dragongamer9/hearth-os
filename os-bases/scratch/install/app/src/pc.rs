//! What the installer's screens ask of the PC: the drives and the install (hearth-install), Wi-Fi (NetworkManager's
//! nmcli), the time zones. Everything that can be missing is: then its screen says so and the install goes on.

use futures::channel::mpsc::{unbounded, UnboundedReceiver};
use serde_json::Value;
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};

fn engine() -> String {
    std::env::var("HEARTH_INSTALL").unwrap_or_else(|_| "/bin/hearth-install".into())
}

/// Runs something that takes a while beside the screens.
pub async fn beside<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.await.ok()
}

pub fn drives() -> Result<Value, String> {
    let o = Command::new(engine()).arg("disks").output().map_err(|e| format!("Hearth's installer couldn't be started: {e}"))?;
    serde_json::from_slice(&o.stdout).map_err(|_| "The drives in this PC couldn't be read.".to_string())
}

#[derive(Debug, Clone)]
pub enum Step {
    At(f32, String, String),
    Done,
    Failed(String),
}

fn mover() -> String {
    std::env::var("HEARTH_MOVE").unwrap_or_else(|_| "/bin/hearth-move".into())
}

/// Hearth OS on Debian on this PC, and what putting the new Hearth beside it would be (init/src/moving.rs). Changes nothing.
pub fn look() -> Result<Value, String> {
    let o = Command::new(mover()).arg("look").output().map_err(|e| e.to_string())?;
    serde_json::from_slice(&o.stdout).map_err(|_| "This PC couldn't be looked at".to_string())
}

/// Starts the install; its steps come as they happen.
pub fn install(plan: Value) -> UnboundedReceiver<Step> {
    engine_run(engine(), "run", plan)
}

/// The new Hearth beside the one that's there, or (`out`) taken out again.
pub fn beside_it(plan: Value, out: bool) -> UnboundedReceiver<Step> {
    engine_run(mover(), if out { "undo" } else { "run" }, plan)
}

fn engine_run(program: String, verb: &'static str, plan: Value) -> UnboundedReceiver<Step> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let fail = |e: String| drop(tx.unbounded_send(Step::Failed(e)));
        let mut child = match Command::new(&program).arg(verb).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(c) => c,
            Err(e) => return fail(format!("Hearth's installer couldn't be started: {e}")),
        };
        if let Some(mut i) = child.stdin.take() {
            let _ = i.write_all(plan.to_string().as_bytes());
        }
        let (mut error, mut result) = (None, false);
        for l in child.stdout.take().into_iter().flat_map(|o| std::io::BufReader::new(o).lines()).map_while(Result::ok) {
            if let Some(v) = l.strip_prefix("stage: ").and_then(|j| serde_json::from_str::<Value>(j).ok()) {
                let word = |k: &str| v[k].as_str().unwrap_or("").to_string();
                let _ = tx.unbounded_send(Step::At(v["pct"].as_f64().unwrap_or(0.0) as f32, word("stage"), word("text")));
            } else if let Some(e) = l.strip_prefix("error: ") {
                error = Some(e.to_string());
            } else if l.starts_with("result: ") {
                result = true;
            }
        }
        let ok = child.wait().is_ok_and(|s| s.success());
        match error {
            None if ok && result => drop(tx.unbounded_send(Step::Done)),
            e => fail(e.unwrap_or_else(|| "It stopped.".into())),
        }
    });
    rx
}

#[derive(Debug, Clone, PartialEq)]
pub struct Net {
    pub name: String,
    pub signal: u32,
    pub locked: bool,
    pub here: bool,
}

#[derive(Debug, Clone)]
pub enum Wifi {
    None,
    /// There's Wi-Fi, and it's switched off.
    Off,
    Nets(Vec<Net>),
}

/// One line of `nmcli -t` (":" between fields, "\:" inside one).
fn fields(l: &str) -> Vec<String> {
    let (mut v, mut esc) = (vec![String::new()], false);
    for c in l.chars() {
        match c {
            _ if esc => {
                v.last_mut().unwrap().push(c);
                esc = false;
            }
            '\\' => esc = true,
            ':' => v.push(String::new()),
            c => v.last_mut().unwrap().push(c),
        }
    }
    v
}

pub fn nets(text: &str) -> Vec<Net> {
    let mut v: Vec<Net> = Vec::new();
    for f in text.lines().map(fields).filter(|f| f.len() == 4 && !f[1].is_empty()) {
        let n = Net { here: f[0] == "*", name: f[1].clone(), signal: f[2].parse().unwrap_or(0), locked: !f[3].is_empty() && f[3] != "--" };
        match v.iter_mut().find(|x| x.name == n.name) {
            Some(x) => {
                x.here |= n.here;
                x.signal = x.signal.max(n.signal);
            }
            None => v.push(n),
        }
    }
    v.sort_by_key(|n| (!n.here, std::cmp::Reverse(n.signal)));
    v
}

pub fn wifi() -> Wifi {
    let has = Command::new("nmcli").args(["-t", "-f", "TYPE", "device"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l == "wifi"));
    if !has {
        return Wifi::None;
    }
    if Command::new("nmcli").args(["radio", "wifi"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "disabled") {
        return Wifi::Off;
    }
    let o = Command::new("nmcli").args(["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "yes"]).output();
    Wifi::Nets(o.map(|o| nets(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default())
}

/// Switches Wi-Fi on, and looks. (Off with a switch or key of the PC's own, it stays off, and the page says so again.)
pub fn wifi_on() -> Wifi {
    let _ = Command::new("nmcli").args(["radio", "wifi", "on"]).status();
    // the card wakes up, then hears the networks around it
    std::thread::sleep(std::time::Duration::from_secs(4));
    wifi()
}

/// Joins a network. The password goes in through nmcli's question, never on a command line others can read.
pub fn join(name: String, password: Option<String>) -> Result<(), String> {
    let mut c = Command::new("nmcli");
    if password.is_some() {
        c.arg("--ask");
    }
    let mut child = c.args(["device", "wifi", "connect", &name]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("Wi-Fi couldn't be used: {e}"))?;
    if let (Some(mut i), Some(p)) = (child.stdin.take(), password) {
        let _ = writeln!(i, "{p}");
    }
    if child.wait().is_ok_and(|s| s.success()) { Ok(()) } else { Err(format!("Couldn't join {name}. Is the password right?")) }
}

pub fn zones() -> Vec<String> {
    let mut v: Vec<String> = ["zone1970.tab", "zone.tab"]
        .iter()
        .find_map(|f| std::fs::read_to_string(format!("/usr/share/zoneinfo/{f}")).ok())
        .map(|t| t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('\t').nth(2)).map(str::to_string).collect())
        .unwrap_or_default();
    // cities people look for that share another one's rules, and UTC
    for z in ["America/New_York", "America/Chicago", "America/Denver", "America/Los_Angeles", "UTC"] {
        if !v.iter().any(|x| x == z) {
            v.push(z.into());
        }
    }
    v.sort();
    v
}

/// Where this PC is, by its internet address (one question, only when online; the same place the Debian installer asks).
pub fn where_am_i() -> Option<String> {
    let o = Command::new("curl").args(["-fsS", "--max-time", "6", "https://ipapi.co/timezone/"]).output().ok()?;
    let z = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && zones().contains(&z)).then_some(z)
}

/// Game controllers that are connected.
pub fn pads() -> Vec<String> {
    pads_in(&std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default())
}

/// The game controllers in the kernel's list: what has a controller's first button (0x130), or an old joystick's (0x120) and a
/// joystick of its own (js). A controller has no js on a kernel without the old joystick driver (Hearth's own), and a mouse or
/// a controller's motion sensors can have one.
fn pads_in(t: &str) -> Vec<String> {
    let button = |d: &str, n: usize| {
        let words: Vec<u64> = d.lines().find_map(|l| l.strip_prefix("B: KEY=")).unwrap_or("").split_whitespace().rev().map(|w| u64::from_str_radix(w, 16).unwrap_or(0)).collect();
        words.get(n / 64).is_some_and(|w| w >> (n % 64) & 1 == 1)
    };
    let js = |d: &str| d.lines().filter_map(|l| l.strip_prefix("H: Handlers=")).any(|l| l.split_whitespace().any(|h| h.starts_with("js")));
    let mut v: Vec<String> =
        t.split("\n\n").filter(|d| button(d, 0x130) || (js(d) && button(d, 0x120))).filter_map(|d| Some(d.lines().find(|l| l.starts_with("N:"))?.split('"').nth(1)?.to_string())).collect();
    v.dedup();
    v
}

pub fn restart(off: bool) {
    // hearth-init's own (it closes everything properly); the usual names when that isn't here
    for p in if off { ["poweroff", "shutdown"] } else { ["reboot", "restart"] } {
        if Command::new(p).status().is_ok_and(|s| s.success()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks_are_listed_once_the_joined_one_first() {
        let v = nets("*:Casa\\: 5G:60:WPA2\n:Shop:40:\n:Casa\\: 5G:80:WPA2\n:Big:90:WPA2\n::99:WPA2\n");
        assert_eq!(v.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Casa: 5G", "Big", "Shop"]);
        assert!(v[0].here && v[0].signal == 80 && v[0].locked && !v[2].locked);
    }

    #[test]
    fn a_mouse_or_motion_sensor_is_not_a_controller() {
        let t = "N: Name=\"Microsoft Vmbus HID-compliant Mouse\"\nH: Handlers=mouse0 event3 js0 \nB: EV=1f\nB: KEY=1f0000 0 0 0 0\nB: ABS=3\n\n\
                 N: Name=\"Xbox Wireless Controller\"\nH: Handlers=event5 js1 \nB: EV=20000b\nB: KEY=7cdb000000000000 0 0 0 0\nB: ABS=3003f\n\n\
                 N: Name=\"Wireless Controller Motion Sensors\"\nH: Handlers=event6 js2 \nB: EV=19\nB: ABS=3f\n\n\
                 N: Name=\"Old USB Gamepad\"\nH: Handlers=event7 js3 \nB: EV=1b\nB: KEY=fff00000000 0 0 0 0\n";
        assert_eq!(pads_in(t), ["Xbox Wireless Controller", "Old USB Gamepad"]);
        // Hearth's own kernel: no js at all
        assert_eq!(pads_in(&t.replace("js1 ", "")), ["Xbox Wireless Controller", "Old USB Gamepad"]);
    }
}

/// Turns the picture on every screen, in quarter turns to the right (a handheld whose panel stands on its side).
pub fn rotate(turn: u32) -> Result<(), String> {
    const CANT: &str = "The picture can't be turned on this PC";
    let o = Command::new("wlr-randr").output().map_err(|_| CANT.to_string())?;
    let screens: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with(' ') && !l.trim().is_empty()).filter_map(|l| l.split_whitespace().next()).map(str::to_string).collect();
    if screens.is_empty() {
        return Err(CANT.into());
    }
    for s in screens {
        let way = ["normal", "90", "180", "270"][turn as usize % 4];
        if !Command::new("wlr-randr").args(["--output", &s, "--transform", way]).status().is_ok_and(|s| s.success()) {
            return Err(CANT.into());
        }
    }
    Ok(())
}
