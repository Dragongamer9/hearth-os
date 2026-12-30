//! Finds disks and runs the root install script, relaying its progress.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    thread,
};

use serde_json::Value;

const SCRIPT: &str = "/usr/lib/lumenos/install-disk";
const MIN_DISK_BYTES: u64 = 64 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub path: String,
    pub label: String,
    pub bytes: u64,
}

impl Disk {
    pub fn title(&self) -> String {
        format!("{} ({:.0} GB)", self.label, self.bytes as f64 / 1e9)
    }
    pub fn large_enough(&self) -> bool {
        self.bytes >= MIN_DISK_BYTES
    }
}

pub enum Event {
    Progress(f32, String),
    Failed(String),
    Finished,
}

#[derive(Clone)]
pub struct Install {
    pub disk: String,
    pub user: String,
    pub full_name: String,
    pub password: String,
    pub timezone: String,
}

pub fn disks() -> Vec<Disk> {
    let output = Command::new("lsblk").args(["-J", "-b", "-d", "-o", "PATH,SIZE,MODEL,TYPE,RO"]).output();
    let boot = boot_disk();
    output
        .ok()
        .and_then(|out| parse_disks(&String::from_utf8_lossy(&out.stdout), boot.as_deref()))
        .unwrap_or_default()
}

/// The disk this live system runs from, which must never be offered.
fn boot_disk() -> Option<String> {
    let source = Command::new("findmnt").args(["-nvo", "SOURCE", "/run/archiso/bootmnt"]).output().ok()?;
    let source = String::from_utf8_lossy(&source.stdout).trim().to_string();
    if source.is_empty() {
        return None;
    }
    let parent = Command::new("lsblk").args(["-ndo", "PKNAME", &source]).output().ok()?;
    let parent = String::from_utf8_lossy(&parent.stdout).trim().to_string();
    Some(if parent.is_empty() { source } else { format!("/dev/{parent}") })
}

pub fn parse_disks(json: &str, boot: Option<&str>) -> Option<Vec<Disk>> {
    let value: Value = serde_json::from_str(json).ok()?;
    let devices = value.get("blockdevices")?.as_array()?;
    Some(
        devices
            .iter()
            .filter(|d| d.get("type").and_then(Value::as_str) == Some("disk"))
            .filter(|d| !d.get("ro").and_then(Value::as_bool).unwrap_or(false))
            .filter(|d| !d.get("path").and_then(Value::as_str).unwrap_or("").starts_with("/dev/zram"))
            .filter_map(|d| {
                let path = d.get("path")?.as_str()?.to_string();
                let bytes = d.get("size")?.as_u64()?;
                let label = d.get("model").and_then(Value::as_str).map(str::trim).filter(|m| !m.is_empty());
                let label = label.unwrap_or(path.as_str()).to_string();
                (Some(path.as_str()) != boot && bytes > 0).then_some(Disk { path, label, bytes })
            })
            .collect(),
    )
}

pub fn timezones() -> Vec<String> {
    Command::new("timedatectl")
        .arg("list-timezones")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

pub fn valid_username(name: &str) -> bool {
    let mut chars = name.chars();
    name != "root"
        && name.len() <= 32
        && chars.next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

pub fn suggest_username(full_name: &str) -> String {
    full_name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .skip_while(char::is_ascii_digit)
        .collect()
}

pub fn parse_line(line: &str) -> Option<Event> {
    if let Some(rest) = line.strip_prefix("@progress ") {
        let (percent, text) = rest.split_once(' ')?;
        return Some(Event::Progress(percent.parse::<f32>().ok()? / 100.0, text.to_string()));
    }
    line.strip_prefix("@error ").map(|message| Event::Failed(message.to_string()))
}

pub fn run(install: Install, send: impl Fn(Event) + Send + 'static) {
    thread::spawn(move || {
        let child = Command::new("sudo")
            .args(["-n", SCRIPT, "--disk", &install.disk, "--confirm-erase", &install.disk])
            .args(["--user", &install.user, "--full-name", &install.full_name, "--timezone", &install.timezone])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(error) => return send(Event::Failed(format!("The installer couldn't start: {error}"))),
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "{}", install.password);
        }
        let mut failed = false;
        for line in BufReader::new(child.stdout.take().expect("stdout is piped")).lines().map_while(Result::ok) {
            if let Some(event) = parse_line(&line) {
                failed |= matches!(event, Event::Failed(_));
                send(event);
            }
        }
        let success = child.wait().is_ok_and(|status| status.success());
        if success && !failed {
            send(Event::Finished);
        } else if !failed {
            send(Event::Failed("The installation stopped unexpectedly.".into()));
        }
    });
}

pub fn restart() {
    let _ = Command::new("systemctl").arg("reboot").status();
}

#[cfg(test)]
mod tests {
    use super::*;

    const LSBLK: &str = r#"{"blockdevices":[
      {"path":"/dev/nvme0n1","size":512110190592,"model":"Samsung SSD ","type":"disk","ro":false},
      {"path":"/dev/sda","size":16000000000,"model":"USB Stick","type":"disk","ro":false},
      {"path":"/dev/sr0","size":5000000000,"model":"DVD","type":"rom","ro":false},
      {"path":"/dev/loop0","size":3000000000,"model":null,"type":"loop","ro":true},
      {"path":"/dev/zram0","size":137438953472,"model":null,"type":"disk","ro":false},
      {"path":"/dev/vda","size":68719476736,"model":null,"type":"disk","ro":false}
    ]}"#;

    #[test]
    fn lists_only_real_disks_and_hides_the_boot_disk() {
        let disks = parse_disks(LSBLK, Some("/dev/sda")).unwrap();
        let paths: Vec<_> = disks.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(paths, ["/dev/nvme0n1", "/dev/vda"]);
        assert_eq!(disks[0].title(), "Samsung SSD (512 GB)");
        assert_eq!(disks[1].label, "/dev/vda");
    }

    #[test]
    fn small_disks_are_flagged() {
        let disks = parse_disks(LSBLK, None).unwrap();
        assert!(disks[0].large_enough());
        assert!(!disks[1].large_enough());
    }

    #[test]
    fn usernames_match_the_install_script() {
        assert!(valid_username("sam"));
        assert!(valid_username("sam-2"));
        assert!(!valid_username("root"));
        assert!(!valid_username("Sam"));
        assert!(!valid_username("1sam"));
        assert!(!valid_username(""));
        assert!(!valid_username("a b"));
        assert_eq!(suggest_username("Sam O'Neil"), "sam");
        assert_eq!(suggest_username("  "), "");
    }

    #[test]
    fn reads_script_output() {
        assert!(matches!(parse_line("@progress 42 Copying lumenOS"), Some(Event::Progress(p, t)) if p == 0.42 && t == "Copying lumenOS"));
        assert!(matches!(parse_line("@error Nope"), Some(Event::Failed(m)) if m == "Nope"));
        assert!(parse_line("mke2fs output").is_none());
    }
}
