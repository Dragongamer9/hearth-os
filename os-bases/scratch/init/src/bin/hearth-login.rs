//! hearth-login: from a started system to someone signed in. A service of hearth-init's (services/login.service), the
//! last one to start. It works out how to draw on this PC's graphics card, then runs greetd (which signs people in,
//! through PAM) with Hearth's login screen, or straight into your desktop when you chose that.
//!
//! It never leaves the PC without a way in. The login screen says when it's really on the screen; if it doesn't within
//! a minute, or greetd keeps ending, the next way is tried: the card's own driver, then drawing on the processor, then
//! a text sign-in. /run/hearth/started-ok is made only for a login screen or a desktop that's really there: it's what
//! makes an update being tried the one that's kept (hearth-init), so a text prompt never counts.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use hearth_init::accounts;
use hearth_init::graphics;

fn say(text: &str) {
    println!("[hearth-login] {text}");
}

const CONF: &str = "/run/hearth/greetd.toml";
const ENV: &str = "/run/hearth/graphics.env";
const OK: &str = "/run/hearth/started-ok";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Card,
    Processor,
    Text,
}

impl Way {
    fn next(self) -> Way {
        match self {
            Way::Card => Way::Processor,
            _ => Way::Text,
        }
    }
}

fn card() -> Option<(String, String)> {
    // A card's driver takes a moment after it's loaded (Nvidia's loads its firmware first): wait for one, up to
    // 20 seconds, before settling for the firmware's screen.
    let begun = Instant::now();
    loop {
        let cards = graphics::cards();
        match graphics::pick(&cards) {
            Some((name, driver)) if !graphics::firmware_screen(driver) && !driver.is_empty() => return Some((name.clone(), driver.clone())),
            other if begun.elapsed() > Duration::from_secs(20) => return other.cloned(),
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// What the login screen and the session are told about drawing.
fn drawing(way: Way, driver: &str) -> (String, String) {
    let mut draw = graphics::draw_with(driver);
    // A virtual machine's card draws in 3D when its host lends it a real one (virgl), which only trying shows.
    let virtual_3d = driver == "virtio_gpu" || driver == "virtio-pci";
    if way != Way::Card {
        draw = graphics::software();
    }
    let mut env = String::from("# How to draw on this PC's graphics card, worked out at this start by hearth-login\n");
    if draw.software && !(virtual_3d && way == Way::Card) {
        // wlroots' own drawing on the processor, and Qt's; nothing here needs a graphics driver.
        env.push_str("WLR_RENDERER=pixman\nWLR_RENDERER_ALLOW_SOFTWARE=1\nQT_QUICK_BACKEND=software\nLIBGL_ALWAYS_SOFTWARE=1\nHEARTH_DRAWING=processor\n");
    } else {
        if let Some(m) = draw.mesa.filter(|_| !virtual_3d) {
            env.push_str(&format!("MESA_LOADER_DRIVER_OVERRIDE={m}\n"));
        }
        env.push_str("HEARTH_DRAWING=card\n");
    }
    let words = if virtual_3d && way == Way::Card { "on the virtual machine's card".to_string() } else { draw.words.to_string() };
    (env, words)
}

fn quoted(s: &str) -> String {
    serde_json::Value::from(s).to_string()
}

fn config(way: Way, first: Option<&accounts::Person>, installer: bool) -> String {
    let greeter = match way {
        _ if installer => "/usr/libexec/hearth/hearth-greeter-start installer",
        Way::Text => "agreety --cmd '/usr/libexec/nimbus/hearth-session-start nimbus.desktop'",
        _ => "/usr/libexec/hearth/hearth-greeter-start",
    };
    // The installer needs to write disks: root, on a USB stick's own system only.
    let user = if installer { "root" } else { "greeter" };
    let mut t = format!("# Written by hearth-login at every start\n[terminal]\nvt = 1\n\n[general]\nsource_profile = false\nrunfile = \"/run/hearth/greetd.run\"\n\n[default_session]\ncommand = {}\nuser = \"{user}\"\n", quoted(greeter));
    if let Some(p) = first {
        t.push_str(&format!("\n[initial_session]\ncommand = \"/usr/libexec/nimbus/hearth-session-start nimbus.desktop\"\nuser = {}\n", quoted(&p.name)));
    }
    t
}

fn write(path: &str, text: &str) {
    let tmp = format!("{path}.tmp");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
        say(&format!("couldn't write {path}: {e}"));
    }
}

/// The login screen (or a desktop) says it's there: hearth-greeter-ready, or Mantel's hearth-shell-up, in the runtime
/// folder of whoever shows it.
fn shown() -> Option<String> {
    for e in std::fs::read_dir("/run/user").into_iter().flatten().flatten() {
        for (f, what) in [("hearth-greeter-ready", "the login screen"), ("hearth-installer-ready", "the installer"), ("hearth-shell-up", "the desktop")] {
            if e.path().join(f).exists() {
                return Some(what.into());
            }
        }
    }
    None
}

/// Marks left by the try before don't count.
fn forget() {
    for e in std::fs::read_dir("/run/user").into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(e.path().join("hearth-greeter-ready"));
        let _ = std::fs::remove_file(e.path().join("hearth-installer-ready"));
    }
}

fn signed_in() -> bool {
    std::fs::read_dir("/run/systemd/sessions").into_iter().flatten().flatten().any(|e| {
        let t = std::fs::read_to_string(e.path()).unwrap_or_default();
        t.lines().any(|l| l == "CLASS=user") && t.lines().any(|l| l == "STATE=active" || l == "STATE=online" || l == "ACTIVE=1")
    })
}

/// While this PC has no account: answers the first start's page (hearth-people first, as root). Only the greeter's account
/// can open the socket, and it's gone once there's someone.
fn first_start() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::PermissionsExt;
    let path = accounts::FIRST_SOCKET;
    let _ = std::fs::remove_file(path);
    if !accounts::people(Path::new("/etc")).is_empty() {
        return;
    }
    say("nobody has an account on this PC yet: the first start's page");
    let listener = match std::os::unix::net::UnixListener::bind(path) {
        Ok(l) => l,
        Err(e) => return say(&format!("the first start's page can't make an account ({path}: {e})")),
    };
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    if let Some(g) = accounts::lookup("greeter") {
        let _ = std::os::unix::fs::chown(path, Some(g.uid), Some(g.gid));
    }
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let mut line = String::new();
            if BufReader::new((&s).take(64 << 10)).read_line(&mut line).is_err() {
                continue;
            }
            let out = Command::new("/bin/hearth-people").arg("first").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().and_then(|mut c| {
                if let Some(mut i) = c.stdin.take() {
                    i.write_all(line.as_bytes())?;
                }
                c.wait_with_output()
            });
            let (ok, text) = match out {
                Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string()),
                Err(e) => (false, serde_json::json!({"error": format!("The account couldn't be made ({e}).")}).to_string()),
            };
            let _ = (&s).write_all(format!("{text}\n").as_bytes());
            if ok {
                say("the first account was made");
                let _ = std::fs::remove_file(path);
                return;
            }
        }
    });
}

fn stop(mut c: Child) {
    unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(5) {
        if !matches!(c.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = c.kill();
    let _ = c.wait();
}

fn main() {
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let has = |w: &str| cmdline.split_whitespace().any(|x| x == w);
    if has("hearth.test=1") && !has("hearth.test.login=1") {
        say("a test start: no login screen");
        return;
    }
    let greetd = ["/usr/bin/greetd", "/bin/greetd"].into_iter().find(|p| Path::new(p).exists());
    let Some(greetd) = greetd else {
        say("greetd isn't in this system: nobody can sign in");
        return;
    };
    let _ = std::fs::create_dir_all("/run/hearth");
    let installer = has("hearth.installer=1");
    let card = card();
    let driver = card.as_ref().map(|c| c.1.clone()).unwrap_or_default();
    let mut way = match &card {
        None => Way::Text,
        Some(_) if has("hearth.safe=1") => Way::Processor,
        Some((_, d)) if graphics::firmware_screen(d) => Way::Processor,
        Some(_) => Way::Card,
    };
    if way == Way::Processor {
        // nimbus-session's own safe start (stock labwc, no Firebox) goes by this file.
        write("/run/hearth/safe-graphics", "1\n");
    }
    match &card {
        Some((n, d)) => say(&format!("the screen is {n} (driver: {})", if d.is_empty() { "none" } else { d })),
        None => say("no screen here (no graphics card and no firmware screen): a text sign-in"),
    }
    let _ = std::fs::remove_file("/run/hearth/greetd.run");
    if !installer {
        first_start();
    }
    // The login screen writes its own messages there.
    if let Some(g) = accounts::lookup("greeter") {
        let _ = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/greeter.log");
        let _ = std::os::unix::fs::chown("/run/log/greeter.log", Some(g.uid), Some(g.gid));
    }
    let mut quick = 0;
    loop {
        let (env, words) = drawing(way, &driver);
        write(ENV, &env);
        // Signed in by itself once a start (greetd keeps that in its run file): signing out shows the login screen.
        let auto = if installer || way == Way::Text { None } else { accounts::auto_sign_in(Path::new("/etc")) };
        write(CONF, &config(way, auto.as_ref(), installer));
        forget();
        // The start-up picture goes just before the login screen (or the desktop) comes: only one can have the screen.
        let _ = Command::new("/bin/pkill").args(["-x", "hearth-splash"]).stderr(Stdio::null()).status();
        say(&match (way, &auto) {
            (Way::Text, _) => "a text sign-in".to_string(),
            (_, _) if installer => format!("the installer, drawn {words}"),
            (_, Some(p)) => format!("signing {} in, drawn {words}", p.name),
            _ => format!("the login screen, drawn {words}"),
        });
        let begun = Instant::now();
        let mut child = match Command::new(greetd).args(["--config", CONF]).stdin(Stdio::null()).spawn() {
            Ok(c) => c,
            Err(e) => {
                say(&format!("couldn't start greetd: {e}"));
                std::thread::sleep(Duration::from_secs(5));
                quick += 1;
                if quick > 5 {
                    return;
                }
                continue;
            }
        };
        let mut up = false;
        let why = loop {
            if let Ok(Some(st)) = child.try_wait() {
                break format!("greetd ended ({st})");
            }
            if !up && way != Way::Text {
                if let Some(what) = shown() {
                    up = true;
                    quick = 0;
                    say(&format!("{what} is on the screen after {} s", begun.elapsed().as_secs()));
                    if !Path::new(OK).exists() {
                        write(OK, &format!("{what}\n"));
                    }
                } else if begun.elapsed() > Duration::from_secs(if signed_in() { 150 } else { 60 }) {
                    stop(child);
                    break "nothing was on the screen in time".into();
                }
            }
            std::thread::sleep(Duration::from_millis(if up { 1000 } else { 250 }));
        };
        if PathBuf::from("/run/hearth/stopping").exists() {
            return;
        }
        if !up || begun.elapsed() < Duration::from_secs(20) {
            quick += 1;
        }
        for l in tail("/run/log/greeter.log", 12) {
            say(&format!("  {l}"));
        }
        if way != Way::Text && (!up || quick >= 3) {
            way = way.next();
            quick = 0;
            if way == Way::Processor {
                write("/run/hearth/safe-graphics", "1\n");
            }
            say(&format!("{why}: trying another way ({})", if way == Way::Text { "a text sign-in" } else { "drawing on the processor" }));
        } else {
            say(&format!("{why}: starting it again"));
            std::thread::sleep(Duration::from_millis(500 * (1 + quick.min(20))));
        }
    }
}

fn tail(p: &str, n: usize) -> Vec<String> {
    let t = String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    let l: Vec<&str> = t.lines().collect();
    l[l.len().saturating_sub(n)..].iter().map(|s| s.chars().take(300).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_always_gets_to_a_way_in() {
        assert_eq!(Way::Card.next().next(), Way::Text);
        assert_eq!(Way::Text.next(), Way::Text);
    }

    #[test]
    fn greetds_settings() {
        let p = accounts::Person { name: "chris".into(), uid: 1000, gid: 1000, full: String::new(), home: "/home/chris".into(), shell: "/bin/bash".into(), groups: vec![] };
        let c = config(Way::Card, Some(&p), false);
        assert!(c.contains("[initial_session]") && c.contains("user = \"chris\"") && c.contains("user = \"greeter\""), "{c}");
        assert!(!config(Way::Card, None, false).contains("initial_session"));
        assert!(config(Way::Text, None, false).contains("agreety"));
        assert!(config(Way::Card, None, true).contains("installer"));
    }

    #[test]
    fn the_processor_draws_when_the_card_cant() {
        assert!(drawing(Way::Card, "amdgpu").0.contains("MESA_LOADER_DRIVER_OVERRIDE=zink"));
        assert!(!drawing(Way::Card, "i915").0.contains("pixman"));
        assert!(drawing(Way::Processor, "i915").0.contains("WLR_RENDERER=pixman"));
        assert!(!drawing(Way::Card, "virtio_gpu").0.contains("pixman") && !drawing(Way::Card, "virtio_gpu").0.contains("kms_swrast"));
    }
}
