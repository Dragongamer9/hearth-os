//! Bluetooth controllers pair by themselves on the Welcome screen: the rules of Hearth's own (hosts/hearth-core
//! system.rs: bt_scan::auto_pads, bt_devices::pair), without the rest of Hearth's core. Controllers only, never a
//! keyboard, mouse or headset; looking stops while one pairs (pairing while looking fails on many adapters); one that
//! doesn't connect is tried again a few times. Nothing here ever holds the installer up.

use futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Bluetooth is on, and controllers are being looked for.
    Looking,
    /// No Bluetooth here (why, in words).
    Off(&'static str),
    Pad { name: String, state: PadState },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadState {
    Paired,
    Pairing,
    Failed,
}

pub const NONE: &str = "No Bluetooth on this PC: plug in a controller with a cable";
const WONT: &str = "Bluetooth won't turn on: plug in a controller with a cable";

/// Which search is the current one: starting or stopping makes the older one end by itself.
static TURN: AtomicU64 = AtomicU64::new(0);

fn ask(args: &[&str]) -> String {
    Command::new("bluetoothctl").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

pub fn valid(mac: &str) -> bool {
    mac.len() == 17 && mac.split(':').count() == 6 && mac.split(':').all(|p| p.len() == 2 && p.bytes().all(|c| c.is_ascii_hexdigit()))
}

#[derive(Debug, PartialEq)]
pub struct Dev {
    pub name: String,
    pub icon: String,
    pub paired: bool,
    pub connected: bool,
}

pub fn info(mac: &str, text: &str) -> Dev {
    let val = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}: ")).map(|v| v.trim().to_string())).unwrap_or_default();
    let name = [val("Alias"), val("Name")].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| mac.into());
    Dev { name, icon: val("Icon"), paired: val("Paired") == "yes", connected: val("Connected") == "yes" }
}

pub fn is_pad(d: &Dev) -> bool {
    let n = d.name.to_lowercase();
    if ["input-keyboard", "input-mouse", "audio-headset", "audio-headphones", "audio-card", "phone", "computer", "video-display"].contains(&d.icon.as_str()) {
        return false;
    }
    if ["headset", "headphone", "earbud", "buds", "speaker", "keyboard", "mouse"].iter().any(|k| n.contains(k)) {
        return false;
    }
    d.icon == "input-gaming" || ["controller", "gamepad", "xbox", "dualsense", "dualshock", "joy-con", "joycon", "8bitdo", "stadia", "gamesir", "flydigi", "nimbus", "kishi", "backbone"].iter().any(|k| n.contains(k))
}

fn known() -> Vec<String> {
    ask(&["devices"]).lines().filter_map(|l| l.strip_prefix("Device ")).filter_map(|l| l.get(..17)).filter(|m| valid(m)).map(str::to_string).collect()
}

fn powered() -> Option<bool> {
    let t = ask(&["show"]);
    t.contains("Controller").then(|| t.contains("Powered: yes"))
}

pub fn stop() {
    TURN.fetch_add(1, Ordering::SeqCst);
}

/// Looks until `stop` (or the next `start`).
pub fn start() -> UnboundedReceiver<News> {
    let me = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    let (tx, rx) = unbounded();
    std::thread::spawn(move || look(me, &tx));
    rx
}

fn end(c: &mut Option<Child>) {
    // only the search started here
    if let Some(mut c) = c.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

fn look(me: u64, tx: &UnboundedSender<News>) {
    let alive = || TURN.load(Ordering::SeqCst) == me;
    let tell = |n: News| drop(tx.unbounded_send(n));
    let wait = |ms: u64| {
        for _ in 0..ms / 100 {
            if !alive() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // No Bluetooth, or not yet (it may be starting up): said once, and looked at again now and then.
    let mut said = None;
    loop {
        if !alive() {
            return;
        }
        let why = match powered() {
            Some(true) => break,
            Some(false) => {
                let _ = Command::new("rfkill").args(["unblock", "bluetooth"]).status();
                ask(&["power", "on"]);
                if powered() == Some(true) {
                    break;
                }
                WONT
            }
            None => NONE,
        };
        if said != Some(why) {
            said = Some(why);
            tell(News::Off(why));
        }
        wait(8000);
    }
    tell(News::Looking);
    let mut scan: Option<Child> = None;
    let mut tried: HashMap<String, (Instant, u32)> = HashMap::new();
    let mut shown: Vec<String> = Vec::new();
    while alive() {
        if scan.as_mut().is_none_or(|c| !matches!(c.try_wait(), Ok(None))) {
            scan = Command::new("bluetoothctl").args(["--timeout", "120", "scan", "on"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        }
        wait(2000);
        for mac in known() {
            if !alive() {
                break;
            }
            if tried.get(&mac).is_some_and(|(t, n)| t.elapsed() < Duration::from_secs(8) || *n >= 5) {
                continue;
            }
            let d = info(&mac, &ask(&["info", &mac]));
            if !is_pad(&d) {
                continue;
            }
            if d.paired {
                if d.connected && !shown.contains(&mac) {
                    shown.push(mac.clone());
                    tell(News::Pad { name: d.name, state: PadState::Paired });
                }
                continue;
            }
            tried.entry(mac.clone()).and_modify(|x| *x = (Instant::now(), x.1 + 1)).or_insert((Instant::now(), 1));
            tell(News::Pad { name: d.name.clone(), state: PadState::Pairing });
            end(&mut scan);
            let r = pair(&mac);
            println!("bluetooth: {} {}", d.name, r.as_deref().map_or_else(|e| format!("didn't connect: {e}"), |_| "paired".into()));
            if r.is_ok() {
                shown.push(mac);
            }
            tell(News::Pad { name: d.name, state: if r.is_ok() { PadState::Paired } else { PadState::Failed } });
            break;
        }
    }
    end(&mut scan);
    // Only when nothing started looking again meanwhile.
    if TURN.load(Ordering::SeqCst) == me + 1 {
        ask(&["scan", "off"]);
    }
}

/// Pairs, trusts and connects, in one bluetoothctl with an agent that needs no code (controllers have no screen).
fn pair(mac: &str) -> Result<&'static str, String> {
    ask(&["cancel-pairing", mac]);
    let mut c = Command::new("bluetoothctl").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let (Some(mut input), Some(out)) = (c.stdin.take(), c.stdout.take()) else { return Err("no answer".into()) };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let mut say = |t: String| {
        let _ = writeln!(input, "{t}");
        let _ = input.flush();
    };
    let wait = |good: &[&str], bad: &[&str], secs: u64| -> Result<(), String> {
        let until = Instant::now() + Duration::from_secs(secs);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let Ok(l) = rx.recv_timeout(left) else { break };
            if good.iter().any(|k| l.contains(k)) {
                return Ok(());
            }
            if let Some(b) = bad.iter().find(|k| l.contains(*k)) {
                return Err(l.split(b).nth(1).unwrap_or("").trim_start_matches(':').trim().to_string());
            }
        }
        Err("it took too long".into())
    };
    say("agent NoInputNoOutput".into());
    say("default-agent".into());
    say("scan off".into());
    std::thread::sleep(Duration::from_millis(600));
    say(format!("pair {mac}"));
    let r = wait(&["Pairing successful", "AlreadyExists"], &["Failed to pair"], 40);
    if r.is_ok() {
        say(format!("trust {mac}"));
        let _ = wait(&["trust succeeded"], &["Failed to set trusted"], 5);
        say(format!("connect {mac}"));
        // controllers often connect by themselves right after pairing: either way is fine
        let _ = wait(&["Connection successful", "Connected: yes"], &["Failed to connect"], 15);
    } else {
        // forgotten, so the next try starts clean
        say(format!("remove {mac}"));
        std::thread::sleep(Duration::from_millis(500));
    }
    say("quit".into());
    std::thread::sleep(Duration::from_millis(200));
    let _ = c.kill();
    let _ = c.wait();
    r.map(|_| "paired")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_controllers_are_paired() {
        let d = |t: &str| info("AA:BB:CC:DD:EE:FF", t);
        assert!(is_pad(&d("\tName: Xbox Wireless Controller\n\tAlias: Xbox Wireless Controller\n\tIcon: input-gaming\n\tPaired: no\n")));
        assert!(is_pad(&d("\tAlias: 8BitDo Pro 2\n")));
        assert!(!is_pad(&d("\tAlias: Xbox Wireless Headset\n\tIcon: audio-headset\n")));
        assert!(!is_pad(&d("\tAlias: Gaming Keyboard\n")) && !is_pad(&d("\tAlias: Sam's Phone\n\tIcon: phone\n")));
        assert!(d("Paired: yes\nConnected: yes\n").connected);
        assert!(valid("AA:BB:CC:DD:EE:0f") && !valid("AA:BB:CC:DD:EE:FF\nremove *") && !valid("AA-BB"));
    }
}
