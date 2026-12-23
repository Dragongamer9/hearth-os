//! Hearth's service manager (the start of it): background programs listed in /etc/hearth/services, started at boot
//! and started again when they stop (waiting longer each time, up to 30 seconds, so a broken one can't flood the
//! machine).
//!
//! A service file (`name.service`), one setting a line:
//! ```text
//! run = /bin/sh -c "while true; do date > /run/heartbeat; sleep 1; done"
//! restart = always        # or never
//! ```

use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: String,
    pub run: Vec<String>,
    pub restart: bool,
}

/// Splits a command line into words, keeping "quoted parts" together.
pub fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => {
                quote = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() || any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() || any {
        out.push(cur);
    }
    out
}

pub fn parse(name: &str, text: &str) -> Result<Service, String> {
    let mut run = None;
    let mut restart = true;
    for line in text.lines() {
        let line = line.split(" #").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { return Err(format!("{name}: \"{line}\" isn't setting = value")) };
        match k.trim() {
            "run" => run = Some(words(v.trim())),
            "restart" => restart = v.trim() != "never",
            other => return Err(format!("{name}: \"{other}\" isn't a setting (run, restart)")),
        }
    }
    let run = run.filter(|r| !r.is_empty()).ok_or(format!("{name}: it has no run = line"))?;
    Ok(Service { name: name.to_string(), run, restart })
}

pub fn load(dir: &Path) -> (Vec<Service>, Vec<String>) {
    let mut services = Vec::new();
    let mut problems = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "service")).collect();
    files.sort();
    for f in files {
        let name = f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| parse(&name, &t)) {
            Ok(s) => services.push(s),
            Err(e) => problems.push(e),
        }
    }
    (services, problems)
}

struct Running {
    child: Option<Child>,
    started: Instant,
    /// How long to wait before starting it again (doubles each quick failure).
    wait: Duration,
    next_start: Option<Instant>,
}

/// Seconds since 1970.
pub fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct Manager {
    services: Vec<Service>,
    running: HashMap<String, Running>,
    pub log: Vec<String>,
}

impl Manager {
    pub fn new(services: Vec<Service>) -> Manager {
        Manager { services, running: HashMap::new(), log: Vec::new() }
    }

    fn start(&mut self, i: usize) {
        let s = self.services[i].clone();
        let r = self.running.entry(s.name.clone()).or_insert(Running { child: None, started: Instant::now(), wait: Duration::from_millis(250), next_start: None });
        // What it says goes to its log, /run/log/<name>.log.
        let log = std::fs::OpenOptions::new().create(true).append(true).open(format!("/run/log/{}.log", s.name)).ok();
        let mut cmd = Command::new(&s.run[0]);
        cmd.args(&s.run[1..]);
        if let Some(f) = log {
            if let Ok(f2) = f.try_clone() {
                cmd.stdout(f).stderr(f2);
            }
        }
        match cmd.spawn() {
            Ok(c) => {
                self.log.push(format!("started {} (process {})", s.name, c.id()));
                r.child = Some(c);
                r.started = Instant::now();
                r.next_start = None;
            }
            Err(e) => {
                self.log.push(format!("couldn't start {}: {e}", s.name));
                r.next_start = Some(Instant::now() + r.wait);
                r.wait = (r.wait * 2).min(Duration::from_secs(30));
            }
        }
    }

    pub fn start_all(&mut self) {
        for i in 0..self.services.len() {
            self.start(i);
        }
    }

    /// Notices services that stopped and starts them again when it's time. Call often.
    pub fn tick(&mut self) {
        for i in 0..self.services.len() {
            let s = self.services[i].clone();
            let Some(r) = self.running.get_mut(&s.name) else { continue };
            if let Some(c) = &mut r.child {
                if let Ok(Some(status)) = c.try_wait() {
                    // A service that ran a while before stopping starts again quickly; one that keeps failing waits longer.
                    if r.started.elapsed() > Duration::from_secs(10) {
                        r.wait = Duration::from_millis(250);
                    }
                    let msg = format!("{} stopped ({status})", s.name);
                    r.child = None;
                    if s.restart {
                        r.next_start = Some(Instant::now() + r.wait);
                        r.wait = (r.wait * 2).min(Duration::from_secs(30));
                        self.log.push(format!("{msg}; starting it again"));
                    } else {
                        self.log.push(msg);
                    }
                }
            }
            let due = self.running.get(&s.name).and_then(|r| r.next_start).is_some_and(|t| Instant::now() >= t);
            if due {
                self.start(i);
            }
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.services.iter().map(|s| s.name.as_str())
    }

    /// The process number a service runs as now.
    pub fn pid(&self, name: &str) -> Option<u32> {
        self.running.get(name).and_then(|r| r.child.as_ref()).map(|c| c.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_files_are_read() {
        let s = parse("beat", "# a heartbeat\nrun = /bin/sh -c \"while true; do date > /run/heartbeat; sleep 1; done\"\nrestart = always\n").unwrap();
        assert_eq!(s.run, ["/bin/sh", "-c", "while true; do date > /run/heartbeat; sleep 1; done"]);
        assert!(s.restart);
        assert!(!parse("x", "run = /bin/true\nrestart = never").unwrap().restart);
        assert!(parse("x", "restart = always").is_err());
        assert!(parse("x", "colour = red\nrun = /bin/true").is_err());
        assert_eq!(words("a 'b c' \"\" d"), ["a", "b c", "", "d"]);
    }
}
