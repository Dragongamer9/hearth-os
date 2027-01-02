//! The part that runs as root: hearth-move, asked for once with the admin password and then told what to do, a line each way. And the two files anybody
//! on this PC may read: how far the download is, and how the last try went.

use futures::channel::mpsc::{unbounded, UnboundedReceiver};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;

static TO: Mutex<Option<ChildStdin>> = Mutex::new(None);

#[derive(Debug, Clone)]
pub enum Said {
    Line(Value),
    /// It isn't there any more, or never was: the password wasn't given, or it stopped.
    Gone,
}

/// Beside this program: both come with the app.
fn beside(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| name.into())
}

/// Asks for the password and starts it. What it says comes as it says it.
pub fn start() -> UnboundedReceiver<Said> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let child = Command::new("pkexec").arg(beside("hearth-move")).arg("serve").arg(beside("has.json")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        if let Ok(mut c) = child {
            *TO.lock().unwrap_or_else(|e| e.into_inner()) = c.stdin.take();
            ask("look");
            for l in c.stdout.take().into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    let _ = tx.unbounded_send(Said::Line(v));
                }
            }
            let _ = c.wait();
        }
        *TO.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = tx.unbounded_send(Said::Gone);
    });
    rx
}

/// false: nobody is there to hear it (the password has to be given first).
pub fn ask(what: &str) -> bool {
    let mut g = TO.lock().unwrap_or_else(|e| e.into_inner());
    g.as_mut().is_some_and(|i| writeln!(i, "{}", json!({"do": what})).and_then(|()| i.flush()).is_ok())
}

fn read(p: &str) -> Value {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}
pub fn progress() -> Value {
    read("/run/brackhorn-setup/progress.json")
}
pub fn after() -> Value {
    read("/var/lib/brackhorn-setup/after.json")
}

/// This app opens by itself at the next sign-in: after the setup, or after the PC's own settings. It takes that away again when it opens.
pub fn open_next_time(on: bool) {
    let Some(d) = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))) else { return };
    let f = d.join("autostart/brackhorn-update-after.desktop");
    if !on {
        let _ = std::fs::remove_file(f);
        return;
    }
    let me = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let _ = std::fs::create_dir_all(d.join("autostart"));
    let _ = std::fs::write(f, format!("[Desktop Entry]\nType=Application\nName=Update to Brackhorn\nExec=\"{me}\" --after\nX-GNOME-Autostart-enabled=true\n"));
}

/// The window was closed while it downloads: another copy waits, says when it's ready, and opens the window then.
pub fn wait_for_it() {
    use std::os::unix::process::CommandExt;
    let me = std::env::current_exe().unwrap_or_default();
    let mut c = Command::new(me);
    c.arg("--wait").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let _ = c.spawn();
}

/// (--wait) Until the download ends one way or the other.
pub fn waiting() {
    let mut same = (0u64, 0);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let p = progress();
        let (title, text) = match p["state"].as_str() {
            Some("getting") => {
                let n = p["done"].as_u64().unwrap_or(0);
                same = if n == same.0 { (n, same.1 + 1) } else { (n, 0) };
                // (ten minutes without a byte and without a word: it isn't running any more)
                if same.1 > 300 { return } else { continue }
            }
            Some("ready") => ("Brackhorn is ready", "It’s downloaded. Restart when you like to set it up."),
            Some("failed") => ("Brackhorn couldn’t be downloaded", "Open Update to Brackhorn to try again."),
            _ => return,
        };
        let _ = Command::new("notify-send").args(["-a", "Update to Brackhorn", "-i", "brackhorn-update", title, text]).status();
        let _ = Command::new(std::env::current_exe().unwrap_or_default()).spawn();
        return;
    }
}
