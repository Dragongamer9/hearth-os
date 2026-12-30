//! Runs the update in the background: the OS image through systemd-sysupdated,
//! then Flatpak apps. Share of the loading bar: download 80%, install 5%, apps 15%.

use std::{
    io::Read,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedObjectPath,
};

const SERVICE: &str = "org.freedesktop.sysupdate1";
const MANAGER: &str = "org.freedesktop.sysupdate1.Manager";
const TARGET: &str = "org.freedesktop.sysupdate1.Target";
const JOB: &str = "org.freedesktop.sysupdate1.Job";
const NETWORK_ERROR: &str = "Couldn't update. Check your connection and try again.";

pub enum Event {
    Progress { status: String, fraction: f32 },
    /// `restart` is true when a new OS version will start on the next boot.
    Finished { restart: bool },
    Failed(String),
}

pub fn run(send: impl Fn(Event) + Send + 'static) {
    thread::spawn(move || match update(&send) {
        Ok(restart) => send(Event::Finished { restart }),
        Err(message) => send(Event::Failed(message)),
    });
}

fn update(send: &impl Fn(Event)) -> Result<bool, String> {
    send(Event::Progress { status: "Checking for updates".into(), fraction: 0.0 });
    let restart = update_os(send).map_err(|error| {
        eprintln!("lumen-update: OS update failed: {error}");
        NETWORK_ERROR.to_string()
    })?;
    update_apps(send)?;
    Ok(restart)
}

fn update_os(send: &impl Fn(Event)) -> zbus::Result<bool> {
    let connection = Connection::system()?;
    let manager = Proxy::new(&connection, SERVICE, "/org/freedesktop/sysupdate1", MANAGER)?;
    let targets: Vec<(String, String, OwnedObjectPath)> = manager.call("ListTargets", &())?;
    let Some((_, _, path)) = targets.into_iter().find(|(class, _, _)| class == "host") else {
        return Err(zbus::Error::Failure("no host update target".into()));
    };
    let target = Proxy::new(&connection, SERVICE, path, TARGET)?;

    let version: String = target.call("CheckNew", &())?;
    if version.is_empty() {
        return Ok(false);
    }
    let finished = watch_finished_jobs(connection.clone());
    run_job(&connection, &target, "Acquire", &version, &finished, send, "Downloading update", 0.0, 0.80)?;
    run_job(&connection, &target, "Install", &version, &finished, send, "Installing update", 0.80, 0.85)?;
    Ok(true)
}

fn watch_finished_jobs(connection: Connection) -> mpsc::Receiver<(u64, i32)> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || -> zbus::Result<()> {
        let manager = Proxy::new(&connection, SERVICE, "/org/freedesktop/sysupdate1", MANAGER)?;
        for message in manager.receive_signal("JobRemoved")? {
            let (id, _path, status): (u64, OwnedObjectPath, i32) = message.body().deserialize()?;
            if tx.send((id, status)).is_err() {
                break;
            }
        }
        Ok(())
    });
    // Subscribing happens on that thread, so give it a moment before starting a job.
    thread::sleep(Duration::from_millis(300));
    rx
}

#[allow(clippy::too_many_arguments)]
fn run_job(
    connection: &Connection,
    target: &Proxy,
    method: &str,
    version: &str,
    finished: &mpsc::Receiver<(u64, i32)>,
    send: &impl Fn(Event),
    status: &str,
    from: f32,
    to: f32,
) -> zbus::Result<()> {
    let (_, id, path): (String, u64, OwnedObjectPath) = target.call(method, &(version, 0u64))?;
    let job = Proxy::new(connection, SERVICE, path, JOB)?;
    loop {
        match finished.recv_timeout(Duration::from_millis(250)) {
            Ok((finished_id, 0)) if finished_id == id => return Ok(()),
            Ok((finished_id, code)) if finished_id == id => {
                return Err(zbus::Error::Failure(format!("{method} exited with status {code}")));
            }
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(zbus::Error::Failure("lost connection to systemd-sysupdated".into()));
            }
        }
        // The job object disappears as it finishes, so a failed read isn't an error.
        if let Ok(percent) = job.get_property::<u32>("Progress") {
            let fraction = from + (to - from) * percent.min(100) as f32 / 100.0;
            send(Event::Progress { status: format!("{status} ({percent}%)"), fraction });
        }
    }
}

fn update_apps(send: &impl Fn(Event)) -> Result<(), String> {
    send(Event::Progress { status: "Updating apps".into(), fraction: 0.85 });
    update_flatpaks("--system", send, 0.85, 0.95)?;
    update_flatpaks("--user", send, 0.95, 1.0)
}

fn update_flatpaks(scope: &str, send: &impl Fn(Event), from: f32, to: f32) -> Result<(), String> {
    let mut child = Command::new("flatpak")
        .args(["update", scope, "--noninteractive", "--assumeyes"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Couldn't start the app updater: {error}"))?;

    // Flatpak prints "Updating 2/5…" as it works through its list.
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while matches!(stdout.read(&mut byte), Ok(1)) {
        if byte[0] != b'\n' && byte[0] != b'\r' {
            line.push(byte[0]);
            continue;
        }
        if let Some(step) = step_fraction(&String::from_utf8_lossy(&line)) {
            send(Event::Progress { status: "Updating apps".into(), fraction: from + (to - from) * step });
        }
        line.clear();
    }

    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        _ => Err(NETWORK_ERROR.into()),
    }
}

/// Reads "3/8" out of a line of Flatpak output, as the fraction of steps started.
pub fn step_fraction(line: &str) -> Option<f32> {
    let slash = line.find('/')?;
    let done: String = line[..slash].chars().rev().take_while(char::is_ascii_digit).collect();
    let total: String = line[slash + 1..].chars().take_while(char::is_ascii_digit).collect();
    let done: f32 = done.chars().rev().collect::<String>().parse().ok()?;
    let total: f32 = total.parse().ok()?;
    (total > 0.0 && done <= total).then(|| (done - 1.0).max(0.0) / total)
}

pub fn restart() {
    let _ = Command::new("systemctl").arg("reboot").status();
}

#[cfg(test)]
mod tests {
    use super::step_fraction;

    #[test]
    fn reads_flatpak_steps() {
        assert_eq!(step_fraction("Updating 1/4…"), Some(0.0));
        assert_eq!(step_fraction("Updating 3/4…"), Some(0.5));
    }

    #[test]
    fn ignores_other_lines() {
        assert_eq!(step_fraction("Nothing to do."), None);
        assert_eq!(step_fraction("app/org.example/x86_64"), None);
        assert_eq!(step_fraction("5/0"), None);
    }
}
