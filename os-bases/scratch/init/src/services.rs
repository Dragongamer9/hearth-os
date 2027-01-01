//! Hearth's service manager: background programs started at boot (hearth-init) or when you sign in (hearth-user),
//! in the right order, watched, started again when they stop (waiting longer each time, up to 30 seconds, so a broken
//! one can't flood the machine), with a log each in /var/log/hearth. A failed one is said and never stops the start.
//!
//! Hearth's own service files (`/etc/hearth/services/<name>.service`), one setting a line:
//! ```text
//! run = /bin/sh -c "while true; do date > /run/heartbeat; sleep 1; done"
//! before-run = /bin/mkdir -p /run/thing      # first (more than one is fine)
//! restart = always        # or on-failure, or never
//! kind = oneshot          # runs once and is then done (default: keeps running)
//! after = dbus, network   # starts once those are ready (or have failed: nothing waits for ever)
//! needs = dbus            # the same, and doesn't start when they aren't running
//! ready = path /run/thing.sock    # or: bus org.example.Thing, or: notify (sd_notify's READY=1)
//! user = polkitd          # root when it isn't said
//! env = NAME=value
//! dir = /var/lib/thing
//! autostart = no          # only when something asks for it
//! ```
//! systemd's unit files (a `[Service]` part) are read too (units.rs), because Hearth's helpers and other projects
//! write those; `systemctl` here is hearth-ctl, which talks to this manager (control.rs).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::os::unix::net::UnixDatagram;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::accounts;
use crate::timers::{self, Timer};
use crate::units;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Keeps running; ready as soon as it's started (or as `ready` says).
    Simple,
    /// Runs once and is done.
    Oneshot,
    /// Puts itself in the background; its first process ending with 0 is "started".
    Forking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    Never,
    OnFailure,
    Always,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ready {
    Started,
    Path(String),
    Bus(String),
    Notify,
}

/// One command of a service; `ignore`: it may fail; `full`: as root, whoever the service runs as (systemd's "+").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exec {
    pub argv: Vec<String>,
    pub ignore: bool,
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: String,
    pub description: String,
    pub kind: Kind,
    /// Whether it's wanted at all, by its own check (ExecCondition=): 1 to 254 is "not now", and nothing is wrong.
    pub check: Vec<Exec>,
    pub pre: Vec<Exec>,
    pub run: Vec<Exec>,
    pub post: Vec<Exec>,
    pub stop: Vec<Exec>,
    pub after_stop: Vec<Exec>,
    pub reload: Vec<Exec>,
    pub restart: Restart,
    pub restart_wait: Duration,
    pub after: Vec<String>,
    pub needs: Vec<String>,
    pub wants: Vec<String>,
    pub conflicts: Vec<String>,
    pub ready: Ready,
    pub remain: bool,
    pub user: String,
    pub group: String,
    /// More groups it's in (SupplementaryGroups=: an AI engine and the graphics card).
    pub groups: Vec<String>,
    pub env: Vec<(String, String)>,
    pub env_files: Vec<(String, bool)>,
    pub dir: String,
    pub run_dirs: Vec<String>,
    pub state_dirs: Vec<String>,
    pub conditions: Vec<String>,
    pub pid_file: String,
    pub nice: i32,
    pub stop_wait: Duration,
    pub start_limit: Option<Duration>,
    pub ok_codes: Vec<i32>,
    /// It ended on purpose with one of these: not started again (RestartPreventExitStatus=).
    pub no_restart: Vec<i32>,
    /// Started again at most this many times in this long, then it has failed (StartLimitBurst=, StartLimitIntervalSec=).
    pub tries: Option<(usize, Duration)>,
    pub autostart: bool,
    /// Where it was read from.
    pub path: PathBuf,
}

impl Service {
    pub fn new(name: &str) -> Service {
        Service {
            name: name.to_string(),
            description: name.to_string(),
            kind: Kind::Simple,
            check: vec![],
            pre: vec![],
            run: vec![],
            post: vec![],
            stop: vec![],
            after_stop: vec![],
            reload: vec![],
            restart: Restart::Never,
            restart_wait: Duration::from_millis(250),
            after: vec![],
            needs: vec![],
            wants: vec![],
            conflicts: vec![],
            ready: Ready::Started,
            remain: false,
            user: String::new(),
            group: String::new(),
            groups: vec![],
            env: vec![],
            env_files: vec![],
            dir: String::new(),
            run_dirs: vec![],
            state_dirs: vec![],
            conditions: vec![],
            pid_file: String::new(),
            nice: 0,
            stop_wait: Duration::from_secs(10),
            start_limit: None,
            ok_codes: vec![],
            no_restart: vec![],
            tries: None,
            autostart: true,
            path: PathBuf::new(),
        }
    }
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

fn names_in(v: &str) -> Vec<String> {
    v.split([',', ' ']).map(|x| x.trim().trim_end_matches(".service").to_string()).filter(|x| !x.is_empty()).collect()
}

fn exec(v: &str) -> Exec {
    let (ignore, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v),
    };
    Exec { argv: words(v.trim()), ignore, full: false }
}

/// Reads a service file of Hearth's own kind.
pub fn parse(name: &str, text: &str) -> Result<Service, String> {
    let mut s = Service::new(name);
    s.restart = Restart::Always;
    let mut about: Vec<&str> = Vec::new();
    let mut before_settings = true;
    for line in text.lines() {
        if before_settings {
            if let Some(c) = line.trim().strip_prefix('#') {
                about.push(c.trim());
            }
        }
        let line = line.split(" #").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        before_settings = false;
        let Some((k, v)) = line.split_once('=') else { return Err(format!("{name}: \"{line}\" isn't setting = value")) };
        let v = v.trim();
        match k.trim() {
            "run" => s.run = vec![exec(v)],
            "before-run" => s.pre.push(exec(v)),
            "after-run" => s.post.push(exec(v)),
            "stop" => s.stop.push(exec(v)),
            "after-stop" => s.after_stop.push(exec(v)),
            "reload" => s.reload.push(exec(v)),
            "restart" => {
                s.restart = match v {
                    "never" | "no" => Restart::Never,
                    "on-failure" => Restart::OnFailure,
                    _ => Restart::Always,
                }
            }
            "kind" => {
                s.kind = match v {
                    "oneshot" => Kind::Oneshot,
                    "forking" => Kind::Forking,
                    "simple" | "stays" => Kind::Simple,
                    _ => return Err(format!("{name}: kind is oneshot, forking or simple, not \"{v}\"")),
                }
            }
            "after" => s.after.extend(names_in(v)),
            "needs" => s.needs.extend(names_in(v)),
            "wants" => s.wants.extend(names_in(v)),
            "ready" => {
                s.ready = match v.split_once(' ') {
                    Some(("path", p)) => Ready::Path(p.trim().into()),
                    Some(("bus", b)) => Ready::Bus(b.trim().into()),
                    _ if v == "notify" => Ready::Notify,
                    _ if v == "started" => Ready::Started,
                    _ => return Err(format!("{name}: ready is \"path FILE\", \"bus NAME\" or \"notify\", not \"{v}\"")),
                }
            }
            "user" => s.user = v.into(),
            "group" => s.group = v.into(),
            "env" => match v.split_once('=') {
                Some((a, b)) => s.env.push((a.trim().into(), b.trim().trim_matches('"').into())),
                None => return Err(format!("{name}: env is NAME=value, not \"{v}\"")),
            },
            "env-file" => s.env_files.push((v.trim_start_matches('-').into(), true)),
            "dir" => s.dir = v.into(),
            "if" => s.conditions.push(format!("ConditionPathExists={v}")),
            "nice" => s.nice = v.parse().unwrap_or(0),
            // seconds it gets to end by itself before it's made to
            "stop-wait" => s.stop_wait = Duration::from_secs(v.parse::<u64>().ok().filter(|n| *n <= 90).ok_or(format!("{name}: stop-wait is seconds, 90 at most, not \"{v}\""))?),
            "autostart" => s.autostart = !matches!(v, "no" | "false" | "off"),
            other => return Err(format!("{name}: \"{other}\" isn't a setting (run, before-run, after-run, stop, reload, restart, kind, after, needs, wants, ready, user, group, env, env-file, dir, if, nice, stop-wait, autostart)")),
        }
    }
    if s.run.first().is_none_or(|r| r.argv.is_empty()) {
        return Err(format!("{name}: it has no run = line"));
    }
    if s.kind == Kind::Oneshot {
        s.remain = true;
        if s.restart == Restart::Always && !text.contains("restart") {
            s.restart = Restart::Never;
        }
    }
    if let Some(l) = about.first() {
        s.description = l.trim_end_matches(['.', ':']).to_string();
    }
    Ok(s)
}

/// Reads either kind of file (Hearth's own, or systemd's).
pub fn parse_any(name: &str, text: &str, path: &Path, ctx: &units::Ctx) -> Result<Service, String> {
    let mut s = if text.lines().any(|l| l.trim() == "[Service]") { units::service(name, text, ctx)? } else { parse(name, text)? };
    s.path = path.to_path_buf();
    Ok(s)
}

pub fn load(dir: &Path) -> (Vec<Service>, Vec<String>) {
    let mut services = Vec::new();
    let mut problems = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "service")).collect();
    files.sort();
    for f in files {
        let name = f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| parse_any(&name, &t, &f, &units::Ctx::system())) {
            Ok(s) => services.push(s),
            Err(e) => problems.push(e),
        }
    }
    (services, problems)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    /// Asked to start; waiting for what it comes after.
    Waiting,
    Starting,
    On,
    /// A oneshot that ran and stays "done".
    Done,
    Failed,
    /// Stopped by itself; starts again soon.
    Again,
    Stopping,
}

impl State {
    /// systemctl's words for it: (ActiveState, SubState).
    pub fn systemd(self) -> (&'static str, &'static str) {
        match self {
            State::Off => ("inactive", "dead"),
            State::Waiting | State::Starting => ("activating", "start"),
            State::On => ("active", "running"),
            State::Done => ("active", "exited"),
            State::Failed => ("failed", "failed"),
            State::Again => ("activating", "auto-restart"),
            State::Stopping => ("deactivating", "stop-sigterm"),
        }
    }
    /// Something that comes after it needn't wait any longer.
    fn settled(self) -> bool {
        !matches!(self, State::Waiting | State::Starting)
    }
    pub fn moving(self) -> bool {
        matches!(self, State::Waiting | State::Starting | State::Stopping | State::Again)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Check,
    Pre,
    Main,
    Post,
    Stop,
    AfterStop,
}

struct Running {
    state: State,
    child: Option<Child>,
    /// A service that put itself in the background (kind = forking).
    background: Option<u32>,
    helper: Option<(Phase, Child, bool)>,
    queue: VecDeque<(Phase, Exec)>,
    since: Instant,
    since_unix: u64,
    /// How long to wait before starting it again (doubles each quick failure).
    wait: Duration,
    next_start: Option<Instant>,
    /// While stopping: start again afterwards.
    then_start: bool,
    killed: bool,
    why: String,
    code: i32,
    notify: Option<UnixDatagram>,
    probe: Option<Child>,
    next_probe: Instant,
    restarts: u32,
    /// When it was started again lately (Service::tries).
    again: VecDeque<Instant>,
    group: u32,
}

impl Running {
    fn new() -> Running {
        Running {
            state: State::Off,
            child: None,
            background: None,
            helper: None,
            queue: VecDeque::new(),
            since: Instant::now(),
            since_unix: now_unix(),
            wait: Duration::from_millis(250),
            next_start: None,
            then_start: false,
            killed: false,
            why: String::new(),
            code: 0,
            notify: None,
            probe: None,
            next_probe: Instant::now(),
            restarts: 0,
            again: VecDeque::new(),
            group: 0,
        }
    }
    fn set(&mut self, s: State) {
        if self.state != s {
            self.state = s;
            self.since = Instant::now();
            self.since_unix = now_unix();
        }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// What a manager is for: the whole PC (hearth-init, root) or one person's session (hearth-user).
#[derive(Clone, Debug)]
pub struct Scope {
    pub system: bool,
    /// Hearth's own service files (always started unless turned off).
    pub own: PathBuf,
    /// Where a turned-off one of Hearth's own is noted.
    pub off: PathBuf,
    /// systemd unit folders, the first one found wins; the first is where enable and disable write.
    pub units: Vec<PathBuf>,
    pub logs: PathBuf,
    pub run: PathBuf,
    /// When timers last ran (kept across starts).
    pub stamps: PathBuf,
    pub ctx: units::Ctx,
}

impl Scope {
    pub fn system() -> Scope {
        Scope {
            system: true,
            own: "/etc/hearth/services".into(),
            off: "/etc/hearth/services-off".into(),
            units: ["/etc/systemd/system", "/run/systemd/system", "/usr/lib/systemd/system"].iter().map(PathBuf::from).collect(),
            logs: "/run/log".into(),
            run: "/run/hearth/services".into(),
            stamps: "/var/lib/hearth/timers".into(),
            ctx: units::Ctx::system(),
        }
    }
    pub fn user(home: &str, name: &str, uid: u32, runtime: &str) -> Scope {
        let conf = format!("{home}/.config");
        Scope {
            system: false,
            own: "/etc/hearth/user-services".into(),
            off: format!("{conf}/hearth/user-services-off").into(),
            units: vec![
                format!("{conf}/systemd/user").into(),
                "/etc/systemd/user".into(),
                // what programs beside the system bring (extras.rs)
                "/run/systemd/user".into(),
                format!("{runtime}/systemd/user").into(),
                format!("{home}/.local/share/systemd/user").into(),
                "/usr/lib/systemd/user".into(),
            ],
            logs: format!("{home}/.local/state/hearth/log").into(),
            run: format!("{runtime}/hearth/services").into(),
            stamps: format!("{home}/.local/state/hearth/timers").into(),
            ctx: units::Ctx { home: home.into(), user: name.into(), uid, runtime: runtime.into(), system: false },
        }
    }
}

/// Bigger than this, a log becomes <name>.log.1 (and that one .2): two old ones are kept.
const LOG_MAX: u64 = 2 << 20;

pub struct Manager {
    pub scope: Scope,
    services: BTreeMap<String, Service>,
    running: BTreeMap<String, Running>,
    timers: BTreeMap<String, Timer>,
    /// systemd-run --on-active: services that start once, at that moment.
    later: BTreeMap<String, (Instant, Service)>,
    /// Timers that come round all the time, and went well the last time: said once, until something is wrong.
    round: BTreeSet<String>,
    pub env: BTreeMap<String, String>,
    pub log: Vec<String>,
    last_rotate: Instant,
    started: Instant,
    /// The cores the PC's services are kept on, and the service that asked for it: when that one ends, however it does, it's over.
    cores: Option<(String, String)>,
}

/// What systemctl shows about one unit.
#[derive(Clone, Debug)]
pub struct Info {
    pub name: String,
    pub description: String,
    pub load: &'static str,
    pub state: State,
    pub pid: u32,
    pub enabled: String,
    pub result: String,
    pub code: i32,
    pub since: u64,
    pub path: PathBuf,
    pub restarts: u32,
    pub kind: Kind,
    pub user: String,
    pub why: String,
}

impl Manager {
    pub fn new(services: Vec<Service>) -> Manager {
        Manager::with(Scope::system(), services)
    }

    pub fn with(scope: Scope, services: Vec<Service>) -> Manager {
        Manager {
            scope,
            services: services.into_iter().map(|s| (s.name.clone(), s)).collect(),
            running: BTreeMap::new(),
            timers: BTreeMap::new(),
            later: BTreeMap::new(),
            round: BTreeSet::new(),
            env: BTreeMap::new(),
            log: Vec::new(),
            last_rotate: Instant::now(),
            started: Instant::now(),
            cores: None,
        }
    }

    /// Keeps the PC's services on these cores until `by` ends or it's asked again ("": every core again). What people run is left alone.
    pub fn keep_on_cores(&mut self, list: &str, by: &str) -> Result<(), String> {
        if !self.scope.system {
            return Err("only the PC's own services can be kept on some cores".into());
        }
        let list = list.trim();
        if !list.is_empty() && !crate::cgroup::real_cores(list, &crate::cgroup::online()) {
            return Err(format!("\"{list}\" aren't cores of this PC (it has {})", crate::cgroup::online().trim()));
        }
        self.cores = (!list.is_empty()).then(|| (list.to_string(), by.to_string()));
        let mut wrong = Vec::new();
        for n in self.running.keys() {
            if let Err(e) = crate::cgroup::cores(n, list) {
                wrong.push(format!("{n}: {e}"));
            }
        }
        self.log.push(if list.is_empty() { "the PC's services have every core again".into() } else { format!("the PC's services are kept on cores {list}{}", if by.is_empty() { String::new() } else { format!(", for {by}") }) });
        if wrong.is_empty() { Ok(()) } else { Err(wrong.join("; ")) }
    }

    /// A service is over: what it asked of the others is too.
    fn cores_after(&mut self, name: &str) {
        if self.cores.as_ref().is_some_and(|(_, by)| by == name) {
            if let Err(e) = self.keep_on_cores("", "") {
                self.log.push(format!("giving every core back: {e}"));
            }
        }
    }

    // ------------------------------------------------------------------ finding units

    /// The name without `.service`; another kind keeps its ending.
    pub fn short(name: &str) -> String {
        name.trim_end_matches(".service").to_string()
    }

    /// A unit file in the unit folders (a masked one, a link to /dev/null, is found as it is).
    pub fn unit_file(&self, file: &str) -> Option<PathBuf> {
        self.scope.units.iter().map(|d| d.join(file)).find(|p| std::fs::symlink_metadata(p).is_ok())
    }

    fn masked(path: &Path) -> bool {
        std::fs::canonicalize(path).is_ok_and(|p| p == Path::new("/dev/null"))
    }

    /// Reads a unit file with its drop-ins (`<file>.d/*.conf` in every folder).
    fn unit_text(&self, path: &Path, file: &str) -> Result<String, String> {
        let mut text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for d in self.scope.units.iter().rev() {
            let mut extra: Vec<_> = std::fs::read_dir(d.join(format!("{file}.d"))).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "conf")).collect();
            extra.sort();
            for f in extra {
                if let Ok(t) = std::fs::read_to_string(&f) {
                    text.push('\n');
                    text.push_str(&t);
                }
            }
        }
        Ok(text)
    }

    /// Makes sure `name` is known: Hearth's own first, then systemd's kind (also name@instance).
    pub fn know(&mut self, name: &str) -> Result<(), String> {
        let name = Self::short(name);
        if self.services.contains_key(&name) {
            return Ok(());
        }
        if name.contains('/') || name.is_empty() {
            return Err(format!("\"{name}\" isn't a unit's name"));
        }
        let file = format!("{name}.service");
        let own = self.scope.own.join(&file);
        if own.is_file() {
            let t = std::fs::read_to_string(&own).map_err(|e| e.to_string())?;
            self.services.insert(name.clone(), parse_any(&name, &t, &own, &self.scope.ctx)?);
            return Ok(());
        }
        let found = self.unit_file(&file).map(|p| (p, file.clone())).or_else(|| {
            let (base, _) = name.split_once('@')?;
            let t = format!("{base}@.service");
            self.unit_file(&t).map(|p| (p, t))
        });
        let Some((path, file)) = found else { return Err(format!("Unit {name}.service could not be found.")) };
        if Self::masked(&path) {
            return Err(format!("Unit {name}.service is masked."));
        }
        let text = self.unit_text(&path, &file)?;
        let s = parse_any(&name, &text, &path, &self.scope.ctx)?;
        self.services.insert(name, s);
        Ok(())
    }

    /// The units a target pulls in (its .wants and .requires folders).
    pub fn wanted_by(&self, target: &str) -> Vec<String> {
        let mut v = Vec::new();
        for d in &self.scope.units {
            for kind in ["wants", "requires"] {
                for e in std::fs::read_dir(d.join(format!("{target}.{kind}"))).into_iter().flatten().flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if !Self::masked(&e.path()) && !v.contains(&n) {
                        v.push(n);
                    }
                }
            }
        }
        v.sort();
        v
    }

    /// Reads the files again (systemctl daemon-reload); what's running keeps running.
    pub fn reload_files(&mut self) {
        let busy: Vec<String> = self.running.iter().filter(|(_, r)| r.state != State::Off && r.state != State::Failed).map(|(n, _)| n.clone()).collect();
        let transient: Vec<Service> = self.services.values().filter(|s| s.path.as_os_str().is_empty()).cloned().collect();
        let old = std::mem::take(&mut self.services);
        let (own, problems) = load(&self.scope.own.clone());
        self.log.extend(problems);
        for s in own.into_iter().chain(transient) {
            self.services.insert(s.name.clone(), s);
        }
        for n in busy {
            if !self.services.contains_key(&n) && self.know(&n).is_err() {
                if let Some(s) = old.get(&n) {
                    self.services.insert(n, s.clone());
                }
            }
        }
        for n in self.timers.keys().cloned().collect::<Vec<_>>() {
            if self.timers[&n].active {
                self.start_timer(&n).ok();
            }
        }
    }

    // ------------------------------------------------------------------ asking for things

    /// Whether one of Hearth's own is turned off (kept in a folder of marks, so an update's new file changes nothing).
    fn turned_off(&self, name: &str) -> bool {
        self.scope.off.join(name).exists()
    }

    /// Everything that starts by itself.
    pub fn start_all(&mut self) {
        std::fs::create_dir_all(&self.scope.logs).ok();
        std::fs::create_dir_all(&self.scope.run).ok();
        let own: Vec<String> = self.services.values().filter(|s| s.autostart && !self.turned_off(&s.name)).map(|s| s.name.clone()).collect();
        for n in own {
            self.ask_start(&n);
        }
        let targets: &[&str] = if self.scope.system { &["sysinit.target", "basic.target", "multi-user.target", "graphical.target", "timers.target"] } else { &["basic.target", "default.target", "timers.target"] };
        for t in targets {
            self.start_target(t);
        }
        self.tick();
    }

    fn start_target(&mut self, target: &str) {
        for u in self.wanted_by(target) {
            if let Err(e) = self.start_unit(&u) {
                self.log.push(format!("{u}: {e}"));
            }
        }
    }

    /// systemctl start: a service, a timer or a target.
    pub fn start_unit(&mut self, unit: &str) -> Result<(), String> {
        if unit.ends_with(".timer") {
            return self.start_timer(unit);
        }
        if unit.ends_with(".target") {
            self.start_target(unit);
            return Ok(());
        }
        for other in [".socket", ".path", ".mount", ".slice", ".scope", ".device"] {
            if unit.ends_with(other) {
                return Err(format!("Hearth's service manager doesn't have {other} units"));
            }
        }
        self.know(unit)?;
        self.ask_start(&Self::short(unit));
        self.tick();
        Ok(())
    }

    fn ask_start(&mut self, name: &str) {
        let Some(s) = self.services.get(name).cloned() else { return };
        let r = self.running.entry(name.to_string()).or_insert_with(Running::new);
        match r.state {
            State::Waiting | State::Starting | State::On => return,
            State::Done if s.kind == Kind::Oneshot && s.remain => return,
            State::Stopping => {
                r.then_start = true;
                return;
            }
            _ => {}
        }
        r.next_start = None;
        r.again.clear();
        r.set(State::Waiting);
        for c in &s.conflicts {
            if self.running.get(c).is_some_and(|r| !matches!(r.state, State::Off | State::Failed)) {
                self.stop(c);
            }
        }
        for d in s.needs.iter().chain(&s.wants) {
            if d.ends_with(".target") || d.contains('.') && !d.starts_with("org.") && self.unit_file(d).is_none() {
                continue;
            }
            if self.know(d).is_ok() && !self.running.get(d).is_some_and(|r| matches!(r.state, State::On | State::Done)) {
                self.ask_start(d);
            }
        }
    }

    /// systemctl stop.
    pub fn stop_unit(&mut self, unit: &str) -> Result<(), String> {
        if unit.ends_with(".timer") {
            if let Some(t) = self.timers.get_mut(unit) {
                t.active = false;
            }
            self.later.remove(unit.trim_end_matches(".timer"));
            return Ok(());
        }
        if unit.ends_with(".target") {
            return Ok(());
        }
        let n = Self::short(unit);
        if !self.services.contains_key(&n) {
            self.know(&n)?;
        }
        self.stop(&n);
        self.tick();
        Ok(())
    }

    fn stop(&mut self, name: &str) {
        let Some(s) = self.services.get(name).cloned() else { return };
        let Some(r) = self.running.get_mut(name) else { return };
        r.then_start = false;
        r.next_start = None;
        match r.state {
            State::Off | State::Failed | State::Stopping => {}
            State::Waiting | State::Again => r.set(State::Off),
            State::Starting | State::On | State::Done => {
                r.queue.clear();
                if let Some((_, mut c, _)) = r.helper.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
                r.set(State::Stopping);
                r.killed = false;
                for e in &s.stop {
                    r.queue.push_back((Phase::Stop, e.clone()));
                }
                self.advance_stop(name);
            }
        }
    }

    pub fn restart_unit(&mut self, unit: &str, only_running: bool) -> Result<(), String> {
        if unit.ends_with(".timer") {
            return self.start_timer(unit);
        }
        let n = Self::short(unit);
        self.know(&n)?;
        let state = self.running.get(&n).map(|r| r.state).unwrap_or(State::Off);
        match state {
            State::Off | State::Failed if only_running => Ok(()),
            State::Off | State::Failed | State::Waiting => self.start_unit(&n),
            _ => {
                self.stop(&n);
                if let Some(r) = self.running.get_mut(&n) {
                    if r.state == State::Stopping {
                        r.then_start = true;
                    } else {
                        self.ask_start(&n);
                    }
                }
                self.tick();
                Ok(())
            }
        }
    }

    pub fn reload_unit(&mut self, unit: &str) -> Result<(), String> {
        let n = Self::short(unit);
        self.know(&n)?;
        let s = self.services[&n].clone();
        if self.running.get(&n).map(|r| r.state) != Some(State::On) {
            return Err(format!("{n} isn't running"));
        }
        if s.reload.is_empty() {
            return Err(format!("{n} can't read its settings again while running (no reload)"));
        }
        for e in &s.reload {
            // It ends by itself; PID 1's reaper (or a later try_wait) collects it.
            if let Err(e) = self.spawn(&s, e) {
                return Err(e);
            }
        }
        Ok(())
    }

    pub fn reset_failed(&mut self, unit: Option<&str>) {
        let only = unit.map(Self::short);
        for (n, r) in self.running.iter_mut() {
            if only.as_ref().is_none_or(|o| o == n) && r.state == State::Failed {
                r.set(State::Off);
                r.wait = Duration::from_millis(250);
            }
        }
    }

    /// Nothing made on the spot has this name already, running or waiting for its time.
    fn free(&self, n: &str) -> Result<(), String> {
        if self.later.contains_key(n) {
            return Err(format!("Unit {n}.timer was already loaded or has a fragment file."));
        }
        if self.running.get(n).is_some_and(|r| !matches!(r.state, State::Off | State::Failed | State::Done)) {
            return Err(format!("Unit {n}.service was already loaded or has a fragment file."));
        }
        Ok(())
    }

    /// systemd-run --on-active: the same, once, that much later. `systemctl stop NAME.timer` before then calls it off.
    pub fn run_later(&mut self, s: Service, wait: Duration) -> Result<(), String> {
        self.free(&s.name)?;
        self.later.insert(s.name.clone(), (Instant::now() + wait, s));
        Ok(())
    }

    /// How long until the next of those starts.
    pub fn soonest(&self) -> Option<Duration> {
        self.later.values().map(|(at, _)| at.saturating_duration_since(Instant::now())).min()
    }

    fn run_due(&mut self) {
        let now = Instant::now();
        let due: Vec<String> = self.later.iter().filter(|(_, (at, _))| *at <= now).map(|(n, _)| n.clone()).collect();
        for n in due {
            if let Some((_, s)) = self.later.remove(&n) {
                if let Err(e) = self.run_now(s) {
                    self.log.push(format!("{n}: {e}"));
                }
            }
        }
    }

    /// systemd-run: a service made on the spot; forgotten once it's over.
    pub fn run_now(&mut self, mut s: Service) -> Result<(), String> {
        let n = s.name.clone();
        self.free(&n)?;
        s.path = PathBuf::new();
        self.running.remove(&n);
        self.services.insert(n.clone(), s);
        self.ask_start(&n);
        self.tick();
        Ok(())
    }

    /// systemctl enable / disable: the same links systemd makes (so files that look at them see the same), or, for
    /// Hearth's own services, a mark that turns one off.
    pub fn enable(&mut self, unit: &str, on: bool) -> Result<Vec<String>, String> {
        let file = if unit.contains('.') && !unit.ends_with('.') && [".service", ".timer", ".target", ".socket", ".path"].iter().any(|e| unit.ends_with(e)) { unit.to_string() } else { format!("{unit}.service") };
        let short = Self::short(&file);
        if self.scope.own.join(&file).is_file() {
            let mark = self.scope.off.join(&short);
            if on {
                match std::fs::remove_file(&mark) {
                    Ok(()) => return Ok(vec![format!("{short} starts by itself again")]),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
                    Err(e) => return Err(format!("{}: {e}", mark.display())),
                }
            }
            std::fs::create_dir_all(&self.scope.off).and_then(|_| std::fs::write(&mark, "off\n")).map_err(|e| format!("{}: {e}", mark.display()))?;
            return Ok(vec![format!("{short} doesn't start by itself any more")]);
        }
        let template = file.split_once('@').map(|(b, r)| format!("{b}@.{}", r.rsplit('.').next().unwrap_or("service")));
        let path = self.unit_file(&file).or_else(|| template.as_ref().and_then(|t| self.unit_file(t))).ok_or(format!("Unit file {file} does not exist."))?;
        if Self::masked(&path) {
            return Err(format!("Unit file {} is masked.", path.display()));
        }
        let text = self.unit_text(&path, &file).unwrap_or_default();
        let sec = units::sections(&text);
        let home = self.scope.units[0].clone();
        let mut said = Vec::new();
        if on {
            let mut any = false;
            for (key, ext) in [("WantedBy", "wants"), ("RequiredBy", "requires")] {
                for t in sec.all("Install", key).iter().flat_map(|v| v.split_whitespace()) {
                    let dir = home.join(format!("{t}.{ext}"));
                    let link = dir.join(&file);
                    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                    if std::fs::symlink_metadata(&link).is_err() {
                        std::os::unix::fs::symlink(&path, &link).map_err(|e| format!("{}: {e}", link.display()))?;
                        said.push(format!("Created symlink {} → {}.", link.display(), path.display()));
                    }
                    any = true;
                }
            }
            for a in sec.all("Install", "Also").iter().flat_map(|v| v.split_whitespace()).map(str::to_string).collect::<Vec<_>>() {
                if a != file {
                    said.extend(self.enable(&a, true).unwrap_or_default());
                    any = true;
                }
            }
            if !any {
                return Err(format!("The unit files have no installation config ({file} has no WantedBy=), so it can't be set to start by itself."));
            }
        } else {
            for e in std::fs::read_dir(&home).into_iter().flatten().flatten() {
                let link = e.path().join(&file);
                let n = e.file_name().to_string_lossy().into_owned();
                if (n.ends_with(".wants") || n.ends_with(".requires")) && std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()) {
                    std::fs::remove_file(&link).map_err(|e| format!("{}: {e}", link.display()))?;
                    said.push(format!("Removed {}.", link.display()));
                }
            }
        }
        Ok(said)
    }

    pub fn mask(&mut self, unit: &str, on: bool) -> Result<(), String> {
        let file = if unit.contains('.') { unit.to_string() } else { format!("{unit}.service") };
        let link = self.scope.units[0].join(&file);
        if on {
            if std::fs::symlink_metadata(&link).is_ok_and(|m| !m.file_type().is_symlink()) {
                return Err(format!("{} is a file of its own: not replaced", link.display()));
            }
            std::fs::create_dir_all(&self.scope.units[0]).ok();
            std::fs::remove_file(&link).ok();
            std::os::unix::fs::symlink("/dev/null", &link).map_err(|e| e.to_string())?;
            self.services.remove(&Self::short(&file)).map(|s| self.services.insert(s.name.clone(), s));
        } else if Self::masked(&link) {
            std::fs::remove_file(&link).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn enabled(&self, unit: &str) -> String {
        let file = if [".timer", ".target", ".socket", ".path", ".service"].iter().any(|e| unit.ends_with(e)) { unit.to_string() } else { format!("{unit}.service") };
        let short = Self::short(&file);
        if self.scope.own.join(&file).is_file() {
            let auto = self.services.get(&short).is_none_or(|s| s.autostart);
            return if self.turned_off(&short) || !auto { "disabled" } else { "enabled" }.into();
        }
        let template = file.split_once('@').map(|(b, r)| format!("{b}@.{}", r.rsplit('.').next().unwrap_or("service")));
        let Some(path) = self.unit_file(&file).or_else(|| template.and_then(|t| self.unit_file(&t))) else {
            return if self.services.contains_key(&short) { "transient".into() } else { String::new() };
        };
        if Self::masked(&path) {
            return "masked".into();
        }
        for d in &self.scope.units {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if (n.ends_with(".wants") || n.ends_with(".requires")) && std::fs::symlink_metadata(e.path().join(&file)).is_ok() {
                    return "enabled".into();
                }
            }
        }
        let sec = units::sections(&std::fs::read_to_string(&path).unwrap_or_default());
        if sec.all("Install", "WantedBy").is_empty() && sec.all("Install", "RequiredBy").is_empty() && sec.all("Install", "Also").is_empty() { "static".into() } else { "disabled".into() }
    }

    pub fn info(&mut self, unit: &str) -> Info {
        if unit.ends_with(".timer") || unit.ends_with(".target") {
            let on = if unit.ends_with(".timer") { self.timers.get(unit).is_some_and(|t| t.active) || self.later.contains_key(unit.trim_end_matches(".timer")) } else { true };
            let path = self.unit_file(unit).unwrap_or_default();
            let there = !path.as_os_str().is_empty();
            return Info {
                name: unit.into(),
                description: units::sections(&std::fs::read_to_string(&path).unwrap_or_default()).one("Unit", "Description").unwrap_or_else(|| unit.into()),
                load: if there || on || unit.ends_with(".target") { "loaded" } else { "not-found" },
                state: if on { State::On } else { State::Off },
                pid: 0,
                enabled: self.enabled(unit),
                result: "success".into(),
                code: 0,
                since: 0,
                path,
                restarts: 0,
                kind: Kind::Simple,
                user: String::new(),
                why: String::new(),
            };
        }
        let n = Self::short(unit);
        let known = self.know(&n);
        let enabled = self.enabled(&n);
        let load = match &known {
            Ok(()) => "loaded",
            Err(e) if e.contains("masked") => "masked",
            Err(e) if e.contains("could not be found") => "not-found",
            Err(_) => "error",
        };
        let s = self.services.get(&n);
        let r = self.running.get(&n);
        let state = r.map(|r| r.state).unwrap_or(State::Off);
        Info {
            name: format!("{n}.service"),
            description: s.map(|s| s.description.clone()).unwrap_or_else(|| format!("{n}.service")),
            load,
            state,
            pid: self.pid(&n).unwrap_or(0),
            enabled,
            result: if state == State::Failed { "exit-code".into() } else { "success".into() },
            code: r.map(|r| r.code).unwrap_or(0),
            since: r.map(|r| r.since_unix).unwrap_or(0),
            path: s.map(|s| s.path.clone()).unwrap_or_default(),
            restarts: r.map(|r| r.restarts).unwrap_or(0),
            kind: s.map(|s| s.kind).unwrap_or(Kind::Simple),
            user: s.map(|s| s.user.clone()).unwrap_or_default(),
            why: r.map(|r| r.why.clone()).or(known.err()).unwrap_or_default(),
        }
    }

    /// Every unit file there is (systemctl list-unit-files), with names as systemd writes them.
    pub fn files(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for d in std::iter::once(&self.scope.own).chain(&self.scope.units) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if (n.ends_with(".service") || n.ends_with(".timer")) && !v.contains(&n) && !e.path().is_dir() {
                    v.push(n);
                }
            }
        }
        v.sort();
        v
    }

    /// Units that are known to have been started (systemctl list-units).
    pub fn loaded(&self) -> Vec<String> {
        let mut v: Vec<String> = self.running.keys().map(|n| format!("{n}.service")).collect();
        v.extend(self.timers.iter().filter(|(_, t)| t.active).map(|(n, _)| n.clone()));
        v.extend(self.later.keys().map(|n| format!("{n}.timer")));
        v
    }

    pub fn timer(&self, name: &str) -> Option<&Timer> {
        self.timers.get(name)
    }

    // ------------------------------------------------------------------ timers

    fn start_timer(&mut self, unit: &str) -> Result<(), String> {
        // (hearth-app@ntfy.timer is made from hearth-app@.timer, as services are)
        let path = self.unit_file(unit).or_else(|| self.unit_file(&format!("{}@.timer", unit.split_once('@')?.0))).ok_or(format!("Unit {unit} could not be found."))?;
        if Self::masked(&path) {
            return Err(format!("Unit {unit} is masked."));
        }
        let text = self.unit_text(&path, unit)?;
        let mut t = timers::parse(unit, &text)?;
        t.last = std::fs::read_to_string(self.scope.stamps.join(unit)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        // Already going (the files were read again, or it's started once more): it goes on from where it was. Counted from the start again, all of them
        // would be due at once, and one that has the files read again each time it runs (Saves' backup) kept them all running every minute.
        if let Some(b) = self.timers.get(unit).filter(|b| b.active) {
            t.ran = b.ran;
            t.last = t.last.max(b.last);
        }
        if t.last == 0 && t.persistent {
            // Never ran on this PC: systemd counts from now, not from 1970.
            t.last = now_unix();
            self.stamp(unit, t.last);
        }
        t.active = true;
        t.plan(now_unix(), self.started.elapsed().as_secs(), &timers::local);
        self.timers.insert(unit.to_string(), t);
        Ok(())
    }

    fn stamp(&self, unit: &str, at: u64) {
        let _ = std::fs::create_dir_all(&self.scope.stamps);
        let tmp = self.scope.stamps.join(format!(".{unit}.tmp"));
        if std::fs::write(&tmp, at.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, self.scope.stamps.join(unit));
        }
    }

    fn run_timers(&mut self) {
        let now = now_unix();
        let due: Vec<(String, String)> = self.timers.iter().filter(|(_, t)| t.active && t.next.is_some_and(|n| n <= now)).map(|(n, t)| (n.clone(), t.unit.clone())).collect();
        for (name, unit) in due {
            let state = self.running.get(&Self::short(&unit)).map(|r| r.state);
            if state.is_some_and(|s| matches!(s, State::On | State::Starting | State::Waiting)) {
                // Still busy with the last one: look again in a minute.
                if let Some(t) = self.timers.get_mut(&name) {
                    t.next = Some(now + 60);
                }
                continue;
            }
            let (often, persistent) = self.timers.get(&name).map_or((false, true), |t| (t.often(), t.persistent));
            if !self.round.contains(&Self::short(&unit)) {
                self.log.push(format!("{name}: time for {unit}{}", if often { " (it comes round often: said again only when something is wrong)" } else { "" }));
            }
            if often {
                self.round.insert(Self::short(&unit));
            }
            if let Err(e) = self.start_unit(&unit) {
                self.log.push(format!("{unit}: {e}"));
                self.round.remove(&Self::short(&unit));
            }
            // (only what's made up for after the PC was off needs it kept, as in systemd: a write a minute otherwise)
            if persistent {
                self.stamp(&name, now);
            }
            let up = self.started.elapsed().as_secs();
            if let Some(t) = self.timers.get_mut(&name) {
                t.last = now;
                t.ran = true;
                t.plan(now, up, &timers::local);
            }
        }
    }

    // ------------------------------------------------------------------ running them

    fn log_file(&self, name: &str) -> Option<std::fs::File> {
        std::fs::OpenOptions::new().create(true).append(true).open(self.scope.logs.join(format!("{name}.log"))).ok()
    }

    fn spawn(&self, s: &Service, e: &Exec) -> Result<Child, String> {
        let mut env: BTreeMap<String, String> = self.env.clone();
        env.entry("PATH".into()).or_insert_with(|| "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin".into());
        let who = if s.user.is_empty() || !self.scope.system || e.full { None } else { Some(accounts::lookup(&s.user).ok_or(format!("there's no account called {}", s.user))?) };
        if let Some(w) = &who {
            env.insert("HOME".into(), w.home.clone());
            env.insert("USER".into(), w.name.clone());
            env.insert("LOGNAME".into(), w.name.clone());
        }
        for (f, optional) in &s.env_files {
            match std::fs::read_to_string(f) {
                Ok(t) => {
                    for l in t.lines().map(str::trim).filter(|l| !l.starts_with('#') && !l.starts_with(';')) {
                        if let Some((k, v)) = l.split_once('=') {
                            env.insert(k.trim().into(), v.trim().trim_matches(['"', '\'']).into());
                        }
                    }
                }
                Err(_) if *optional => {}
                Err(e) => return Err(format!("{f}: {e}")),
            }
        }
        for (k, v) in &s.env {
            env.insert(k.clone(), v.clone());
        }
        if !s.run_dirs.is_empty() {
            env.insert("RUNTIME_DIRECTORY".into(), s.run_dirs.join(":"));
        }
        if s.ready == Ready::Notify {
            env.insert("NOTIFY_SOCKET".into(), self.notify_path(&s.name).display().to_string());
        }
        if let Some(p) = self.running.get(&s.name).and_then(|r| r.child.as_ref().map(|c| c.id()).or(r.background)) {
            env.insert("MAINPID".into(), p.to_string());
        }
        let argv = units::expand(&e.argv, &env);
        let Some(first) = argv.first().filter(|a| !a.is_empty()) else { return Err("an empty command".into()) };
        let mut cmd = Command::new(first);
        cmd.args(&argv[1..]).env_clear().envs(&env).stdin(Stdio::null());
        match self.log_file(&s.name).and_then(|f| f.try_clone().ok().map(|g| (f, g))) {
            Some((a, b)) => cmd.stdout(a).stderr(b),
            None => cmd.stdout(Stdio::null()).stderr(Stdio::null()),
        };
        if !s.dir.is_empty() {
            cmd.current_dir(s.dir.trim_start_matches('-'));
        }
        let gid = if s.group.is_empty() || e.full { None } else { accounts::group(&s.group) };
        let nice = s.nice;
        // Everything the child needs is worked out here: after fork only plain system calls are safe.
        let more: Vec<u32> = s.groups.iter().filter_map(|g| accounts::group(g)).collect();
        let ids = who.map(|w| (w.uid, gid.unwrap_or(w.gid), w.groups.into_iter().chain(more).collect::<Vec<_>>()));
        let cgroup = if self.scope.system { crate::cgroup::procs(&s.name) } else { None };
        if let Some((list, by)) = self.cores.as_ref().filter(|_| self.scope.system) {
            // (never the one that asked: when it's started again it asks again)
            let _ = crate::cgroup::cores(&s.name, if *by == s.name { "" } else { list });
        }
        unsafe {
            cmd.pre_exec(move || {
                libc::setsid();
                let mut none: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut none);
                libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
                libc::umask(0o022);
                if let Some(f) = &cgroup {
                    use std::os::fd::AsRawFd;
                    libc::write(f.as_raw_fd(), b"0".as_ptr() as *const libc::c_void, 1);
                }
                if nice != 0 {
                    libc::setpriority(libc::PRIO_PROCESS as _, 0, nice);
                }
                if let Some((uid, gid, groups)) = &ids {
                    if libc::setgroups(groups.len() as _, groups.as_ptr()) != 0 || libc::setgid(*gid) != 0 || libc::setuid(*uid) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                } else if let Some(g) = gid {
                    if libc::setgid(g) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        cmd.spawn().map_err(|e| format!("{first}: {e}"))
    }

    fn notify_path(&self, name: &str) -> PathBuf {
        self.scope.run.join(format!("{name}.notify"))
    }

    /// Begins starting one whose turn it is.
    fn begin(&mut self, name: &str) {
        let s = self.services[name].clone();
        for c in &s.conditions {
            if let Some(why) = units::condition_fails(c) {
                self.log.push(format!("{name}: not needed here ({why})"));
                let r = self.running.get_mut(name).unwrap();
                r.why = why;
                r.set(State::Off);
                return;
            }
        }
        for n in &s.needs {
            if n.ends_with(".target") || n.ends_with(".socket") || n.ends_with(".mount") || n.ends_with(".path") || n.ends_with(".slice") {
                continue;
            }
            if !self.running.get(n).is_some_and(|r| matches!(r.state, State::On | State::Done)) {
                self.log.push(format!("{name}: not started: it needs {n}, which isn't running"));
                let r = self.running.get_mut(name).unwrap();
                r.why = format!("it needs {n}, which isn't running");
                r.code = 1;
                r.set(State::Failed);
                return;
            }
        }
        let who = accounts::lookup(&s.user);
        for d in s.run_dirs.iter().chain(&s.state_dirs) {
            if let Some(w) = &who {
                if let Err(e) = out_of_private(Path::new(d), w.uid, w.gid) {
                    self.log.push(format!("{name}: {d} can't be taken out of the folder only the system may open: {e}"));
                }
            }
            if std::fs::create_dir_all(d).is_ok() {
                if let Some(w) = &who {
                    let _ = std::os::unix::fs::chown(d, Some(w.uid), Some(w.gid));
                }
            }
        }
        let notify = if s.ready == Ready::Notify {
            let p = self.notify_path(name);
            let _ = std::fs::create_dir_all(&self.scope.run);
            let _ = std::fs::remove_file(&p);
            let sock = UnixDatagram::bind(&p).ok();
            if let Some(k) = &sock {
                use std::os::unix::fs::PermissionsExt;
                let _ = k.set_nonblocking(true);
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o666));
            }
            sock
        } else {
            None
        };
        let r = self.running.get_mut(name).unwrap();
        r.notify = notify;
        r.child = None;
        r.background = None;
        r.why.clear();
        r.killed = false;
        r.queue = s.check.iter().map(|e| (Phase::Check, e.clone())).chain(s.pre.iter().map(|e| (Phase::Pre, e.clone()))).chain(s.run.iter().map(|e| (Phase::Main, e.clone()))).collect();
        r.set(State::Starting);
        self.advance(name);
    }

    /// Runs the next command of a service that's starting.
    fn advance(&mut self, name: &str) {
        let s = self.services[name].clone();
        loop {
            let Some((phase, e)) = self.running.get_mut(name).and_then(|r| r.queue.pop_front()) else {
                let r = self.running.get_mut(name).unwrap();
                if s.kind == Kind::Oneshot && r.child.is_none() && r.state == State::Starting {
                    r.wait = Duration::from_millis(250);
                    r.set(if s.remain { State::Done } else { State::Off });
                    if !self.round.contains(name) {
                        self.log.push(format!("{name}: done"));
                    }
                    self.after(name, &s);
                }
                return;
            };
            match self.spawn(&s, &e) {
                Ok(c) => {
                    let id = c.id();
                    let r = self.running.get_mut(name).unwrap();
                    if phase == Phase::Main && s.kind != Kind::Oneshot {
                        self.log.push(format!("started {name} (process {id})"));
                        r.group = id;
                        r.child = Some(c);
                        r.next_probe = Instant::now();
                        if s.kind == Kind::Simple && s.ready == Ready::Started {
                            r.set(State::On);
                            self.after(name, &s);
                        }
                    } else {
                        r.group = id;
                        r.helper = Some((phase, c, e.ignore));
                    }
                    return;
                }
                Err(why) if e.ignore => self.log.push(format!("{name}: {why} (carrying on)")),
                Err(why) => {
                    self.log.push(format!("couldn't start {name}: {why}"));
                    self.ended(name, false, 127, &why);
                    return;
                }
            }
        }
    }

    /// What runs once it's up (ExecStartPost): nothing waits for it.
    fn after(&mut self, name: &str, s: &Service) {
        for e in &s.post {
            if let Err(why) = self.spawn(s, e) {
                self.log.push(format!("{name}: {why} (after starting)"));
            }
        }
    }

    /// The service is over (its main process ended, or a step failed): start it again, or not.
    fn ended(&mut self, name: &str, good: bool, code: i32, why: &str) {
        let s = self.services[name].clone();
        crate::cgroup::kill(&s.name, self.scope.system);
        let r = self.running.get_mut(name).unwrap();
        // Anything it left behind in its own group goes too.
        if r.group != 0 {
            unsafe { libc::kill(-(r.group as i32), libc::SIGTERM) };
        }
        // One that ran a while before stopping starts again quickly; one that keeps failing waits longer.
        if r.state == State::On && r.since.elapsed() > Duration::from_secs(10) {
            r.wait = s.restart_wait.max(Duration::from_millis(250));
        }
        r.child = None;
        r.background = None;
        r.helper = None;
        r.queue.clear();
        r.code = code;
        r.why = why.to_string();
        r.notify = None;
        let mut again = (s.restart == Restart::Always || (s.restart == Restart::OnFailure && !good)) && !s.no_restart.contains(&code);
        if let (true, Some((most, within))) = (again && !(s.kind == Kind::Oneshot && good), s.tries) {
            while r.again.front().is_some_and(|t| t.elapsed() > within) {
                r.again.pop_front();
            }
            if r.again.len() + 1 >= most {
                again = false;
                r.why = format!("{why}; it stopped {} times in a short while, so it isn't started again", r.again.len() + 1);
                self.log.push(format!("{name}: {}", r.why));
            } else {
                r.again.push_back(Instant::now());
            }
        }
        if again && !(s.kind == Kind::Oneshot && good) {
            r.restarts += 1;
            let wait = r.wait.max(s.restart_wait);
            r.next_start = Some(Instant::now() + wait);
            r.wait = (wait * 2).min(Duration::from_secs(30));
            r.set(State::Again);
            self.round.remove(name);
            self.log.push(format!("{name} stopped ({why}); starting it again in {} ms", wait.as_millis()));
        } else {
            r.set(if good { State::Off } else { State::Failed });
            self.round.remove(name);
            self.log.push(format!("{name} stopped ({why})"));
        }
        for e in &s.after_stop {
            let _ = self.spawn(&s, e);
        }
        self.cores_after(name);
    }

    fn alive(pid: u32) -> bool {
        unsafe { libc::kill(pid as i32, 0) == 0 }
    }

    /// One step of stopping: ExecStop first, then TERM to everything of it, then KILL.
    fn advance_stop(&mut self, name: &str) {
        let s = self.services[name].clone();
        loop {
            let r = self.running.get_mut(name).unwrap();
            if let Some((p, c, _)) = &mut r.helper {
                match c.try_wait() {
                    Ok(None) if r.since.elapsed() < s.stop_wait => return,
                    Ok(None) => {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    _ => {}
                }
                let _ = p;
                r.helper = None;
            }
            match r.queue.pop_front() {
                Some((phase, e)) => {
                    if let Ok(c) = self.spawn(&s, &e) {
                        self.running.get_mut(name).unwrap().helper = Some((phase, c, true));
                    }
                }
                None => break,
            }
        }
        let system = self.scope.system;
        let r = self.running.get_mut(name).unwrap();
        let main = r.child.as_ref().map(|c| c.id()).or(r.background);
        if !r.killed {
            r.killed = true;
            r.since = Instant::now();
            if let Some(p) = main {
                unsafe {
                    libc::kill(-(p as i32), libc::SIGTERM);
                    libc::kill(p as i32, libc::SIGTERM);
                }
            }
        }
        let gone = match (&mut r.child, r.background) {
            (Some(c), _) => !matches!(c.try_wait(), Ok(None)),
            (None, Some(p)) => !Self::alive(p),
            (None, None) => true,
        };
        if !gone {
            if r.since.elapsed() > s.stop_wait {
                if let Some(p) = main {
                    unsafe {
                        libc::kill(-(p as i32), libc::SIGKILL);
                        libc::kill(p as i32, libc::SIGKILL);
                    }
                }
            }
            return;
        }
        // Whatever it started and left behind.
        if let Some(p) = main {
            unsafe { libc::kill(-(p as i32), libc::SIGKILL) };
        }
        crate::cgroup::kill(name, system);
        r.child = None;
        r.background = None;
        r.notify = None;
        r.code = 0;
        r.why = "stopped".into();
        r.set(State::Off);
        let again = std::mem::take(&mut r.then_start);
        self.log.push(format!("stopped {name}"));
        for e in &s.after_stop {
            let _ = self.spawn(&s, e);
        }
        self.cores_after(name);
        if again {
            self.ask_start(name);
        }
    }

    fn is_ready(&mut self, name: &str, s: &Service) -> bool {
        let r = self.running.get_mut(name).unwrap();
        match &s.ready {
            Ready::Started => true,
            Ready::Path(p) => Path::new(&p.replace("$XDG_RUNTIME_DIR", self.env.get("XDG_RUNTIME_DIR").map(String::as_str).unwrap_or("/run"))).exists(),
            Ready::Notify => {
                let Some(k) = &r.notify else { return true };
                let mut buf = [0u8; 4096];
                while let Ok(n) = k.recv(&mut buf) {
                    if String::from_utf8_lossy(&buf[..n]).lines().any(|l| l.trim() == "READY=1") {
                        return true;
                    }
                }
                false
            }
            Ready::Bus(b) => {
                if let Some(c) = &mut r.probe {
                    match c.try_wait() {
                        Ok(None) => return false,
                        Ok(Some(st)) if st.success() => {
                            r.probe = None;
                            return true;
                        }
                        _ => {
                            r.probe = None;
                            r.next_probe = Instant::now() + Duration::from_millis(250);
                        }
                    }
                }
                if Instant::now() >= r.next_probe {
                    let which = if self.scope.system { "--system" } else { "--session" };
                    r.probe = Command::new("/bin/sh")
                        .args(["-c", "dbus-send $0 --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.NameHasOwner string:$1 2>/dev/null | grep -q true", which, b])
                        .envs(&self.env)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .ok();
                    r.next_probe = Instant::now() + Duration::from_millis(250);
                }
                false
            }
        }
    }

    /// Notices services that stopped and starts them (again) when it's time. Call often.
    pub fn tick(&mut self) {
        self.run_timers();
        self.run_due();
        // More than one round, so a chain of quick starts doesn't take a tick each.
        for _ in 0..4 {
            let mut moved = false;
            for name in self.running.keys().cloned().collect::<Vec<_>>() {
                let before = self.running[&name].state;
                self.step(&name);
                moved |= self.running.get(&name).map(|r| r.state) != Some(before);
            }
            if !moved {
                break;
            }
        }
        if self.last_rotate.elapsed() > Duration::from_secs(60) {
            self.last_rotate = Instant::now();
            rotate(&self.scope.logs, LOG_MAX);
        }
        // systemd-run's are forgotten once they're over and went well.
        let over: Vec<String> = self.services.iter().filter(|(n, s)| s.path.as_os_str().is_empty() && s.autostart && self.running.get(*n).is_some_and(|r| r.state == State::Off && r.why != "stopped" && r.code == 0 && s.name.starts_with("run-"))).map(|(n, _)| n.clone()).collect();
        for n in over {
            self.services.remove(&n);
            self.running.remove(&n);
        }
    }

    fn step(&mut self, name: &str) {
        let Some(s) = self.services.get(name).cloned() else { return };
        let state = self.running[name].state;
        match state {
            State::Off | State::Done | State::Failed => {}
            State::Waiting => {
                let waited = self.running[name].since.elapsed();
                let blocked: Vec<&String> = s.after.iter().chain(&s.needs).filter(|d| self.running.get(*d).is_some_and(|r| !r.state.settled() || (r.state == State::Again && s.needs.contains(d)))).collect();
                if blocked.is_empty() {
                    self.begin(name);
                } else if waited > Duration::from_secs(60) {
                    self.log.push(format!("{name}: waited a minute for {}: starting anyway", blocked.iter().map(|b| b.as_str()).collect::<Vec<_>>().join(", ")));
                    self.begin(name);
                }
            }
            State::Starting => {
                let r = self.running.get_mut(name).unwrap();
                if let Some((phase, c, ignore)) = &mut r.helper {
                    let check = matches!(phase, Phase::Check);
                    match c.try_wait() {
                        Ok(None) => {
                            if s.start_limit.is_some_and(|l| r.since.elapsed() > l) {
                                let _ = c.kill();
                                let _ = c.wait();
                                self.ended(name, false, 124, "it took too long");
                            }
                        }
                        Ok(Some(st)) => {
                            let good = *ignore || good(&s, st);
                            r.helper = None;
                            if good {
                                self.advance(name);
                            } else if check && st.code().is_some_and(|c| (1..255).contains(&c)) {
                                r.queue.clear();
                                r.why = "its own check says it isn't wanted now".into();
                                r.set(State::Off);
                                self.log.push(format!("{name}: not needed here (its own check says so)"));
                            } else {
                                self.ended(name, false, code(st), &st.to_string());
                            }
                        }
                        Err(_) => {
                            // Collected by someone else (PID 1's reaper): taken as fine.
                            r.helper = None;
                            self.advance(name);
                        }
                    }
                    return;
                }
                if let Some(c) = &mut r.child {
                    match c.try_wait() {
                        Ok(Some(st)) if s.kind == Kind::Forking && st.success() => {
                            r.child = None;
                            r.background = std::fs::read_to_string(&s.pid_file).ok().and_then(|t| t.trim().parse().ok());
                            if r.background.is_some() || s.pid_file.is_empty() || r.since.elapsed() > Duration::from_secs(3) {
                                r.set(State::On);
                                self.after(name, &s);
                            } else {
                                // Its number isn't written yet: look again next time.
                                r.queue.clear();
                            }
                            return;
                        }
                        Ok(Some(st)) => {
                            let g = good(&s, st);
                            self.ended(name, g, code(st), &st.to_string());
                            return;
                        }
                        _ => {}
                    }
                    if s.kind == Kind::Forking {
                        return;
                    }
                    if self.is_ready(name, &s) {
                        let r = self.running.get_mut(name).unwrap();
                        r.set(State::On);
                        self.log.push(format!("{name} is ready"));
                        self.after(name, &s);
                    } else {
                        let r = self.running.get_mut(name).unwrap();
                        if r.since.elapsed() > s.start_limit.unwrap_or(Duration::from_secs(30)) {
                            // Nothing waits for ever, and it isn't ended for being slow to say so.
                            r.set(State::On);
                            self.log.push(format!("{name} is running but hasn't said it's ready; carrying on"));
                        }
                    }
                } else if s.kind == Kind::Forking {
                    r.background = std::fs::read_to_string(&s.pid_file).ok().and_then(|t| t.trim().parse().ok());
                    if r.background.is_some() || r.since.elapsed() > Duration::from_secs(5) {
                        r.set(State::On);
                    }
                }
            }
            State::On => {
                let r = self.running.get_mut(name).unwrap();
                // Keep the notify socket from filling up.
                if let Some(k) = &r.notify {
                    let mut buf = [0u8; 4096];
                    while k.recv(&mut buf).is_ok() {}
                }
                if let Some(c) = &mut r.child {
                    if let Ok(Some(st)) = c.try_wait() {
                        let g = good(&s, st);
                        self.ended(name, g, code(st), &st.to_string());
                    }
                } else if let Some(p) = r.background {
                    if !Self::alive(p) {
                        self.ended(name, true, 0, "it ended");
                    }
                }
            }
            State::Again => {
                if self.running[name].next_start.is_some_and(|t| Instant::now() >= t) {
                    let r = self.running.get_mut(name).unwrap();
                    r.next_start = None;
                    r.set(State::Waiting);
                }
            }
            State::Stopping => self.advance_stop(name),
        }
    }

    /// Whether something is on its way (then tick often).
    pub fn busy(&self) -> bool {
        self.running.values().any(|r| r.state.moving())
    }

    /// Stops everything, the ones that came last first, within `limit` (shutting down, signing out).
    pub fn stop_all(&mut self, limit: Duration) {
        let begun = Instant::now();
        for t in self.timers.values_mut() {
            t.active = false;
        }
        self.later.clear();
        loop {
            let up: Vec<String> = self.running.iter().filter(|(_, r)| !matches!(r.state, State::Off | State::Failed)).map(|(n, _)| n.clone()).collect();
            if up.is_empty() || begun.elapsed() > limit {
                break;
            }
            for n in &up {
                // Not while something that came after it is still up.
                let held = up.iter().any(|o| o != n && self.services.get(o).is_some_and(|s| s.after.contains(n) || s.needs.contains(n)));
                if !held || begun.elapsed() > limit / 2 {
                    self.stop(n);
                }
            }
            for n in &up {
                if self.running[n].state == State::Stopping {
                    self.advance_stop(n);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        for (n, r) in self.running.iter_mut() {
            if let Some(c) = &mut r.child {
                unsafe { libc::kill(-(c.id() as i32), libc::SIGKILL) };
                self.log.push(format!("{n} didn't stop in time: ended"));
            }
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.services.keys().map(|s| s.as_str())
    }

    pub fn state(&self, name: &str) -> State {
        self.running.get(name).map(|r| r.state).unwrap_or(State::Off)
    }

    /// The process number a service runs as now.
    pub fn pid(&self, name: &str) -> Option<u32> {
        self.running.get(name).and_then(|r| r.child.as_ref().map(|c| c.id()).or(r.background))
    }

    /// Every process this manager started and still watches (PID 1 leaves those for it).
    pub fn pids(&self) -> Vec<u32> {
        self.running.values().flat_map(|r| r.child.iter().map(|c| c.id()).chain(r.helper.iter().map(|h| h.1.id())).chain(r.probe.iter().map(|c| c.id())).collect::<Vec<_>>()).collect()
    }
}

fn good(s: &Service, st: ExitStatus) -> bool {
    st.success() || matches!(st.signal(), Some(libc::SIGTERM | libc::SIGHUP | libc::SIGINT | libc::SIGPIPE)) || st.code().is_some_and(|c| s.ok_codes.contains(&c))
}

fn code(st: ExitStatus) -> i32 {
    st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0))
}

/// How serious one of the manager's own lines is: a program that ended by itself and wrongly is an error, one that was asked to isn't.
pub fn how_serious(line: &str) -> hearth_log::Level {
    use hearth_log::Level;
    if line.contains("couldn't start ") || line.contains("so it isn't started again") {
        return Level::Error;
    }
    if let Some((_, why)) = line.split_once(" stopped (") {
        return if why.starts_with("exit status: 0") || why.starts_with("stopped") { Level::Info } else { Level::Error };
    }
    hearth_log::level_of(line)
}

/// Logs over `max` are put aside (<name>.log.1, .2) and go on empty; the programs keep writing to the same file.
pub fn rotate(dir: &Path, max: u64) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "log") || !e.metadata().is_ok_and(|m| m.is_file() && m.len() > max) {
            continue;
        }
        let (one, two) = (p.with_extension("log.1"), p.with_extension("log.2"));
        let _ = std::fs::rename(&one, &two);
        // Opened for appending by whoever writes it, so emptying it is safe. What they wrote while it was copied is copied too.
        let aside = || -> std::io::Result<()> {
            let (mut from, mut to) = (std::fs::OpenOptions::new().read(true).write(true).open(&p)?, std::fs::File::create(&one)?);
            while std::io::copy(&mut from, &mut to)? > 0 {}
            from.set_len(0)
        };
        let _ = aside();
    }
}

/// A service without a user of its own keeps its things in /var/lib/private on Debian, with a link to them: only root may open that folder, and
/// systemd lets the service in by a way of its own. Brought along from there, the link led nowhere for it (the AI models on a home server). Here
/// they're in the service's own folder: given to it first, moved after, so a power cut in between is made good at the next start.
fn out_of_private(d: &Path, uid: u32, gid: u32) -> std::io::Result<()> {
    let (Some(up), Some(name)) = (d.parent(), d.file_name()) else { return Ok(()) };
    let kept = up.join("private").join(name);
    let link = std::fs::read_link(d).ok();
    let leads = link.as_ref().is_some_and(|l| up.join(l) == kept);
    if !(leads || link.is_none() && !d.exists()) || !std::fs::symlink_metadata(&kept).is_ok_and(|m| m.is_dir()) {
        return Ok(());
    }
    crate::layout::own_all(&kept, uid, gid);
    if leads {
        std::fs::remove_file(d)?;
    }
    std::fs::rename(&kept, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-services-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own")).unwrap();
        std::fs::create_dir_all(d.join("etc")).unwrap();
        std::fs::create_dir_all(d.join("usr")).unwrap();
        std::fs::create_dir_all(d.join("log")).unwrap();
        d
    }
    /// The owner's PC (Jan 1, 2027): his home server's AI models came along, and Ollama couldn't open its folder.
    #[test]
    fn what_debian_kept_in_private_is_the_services_own_here() {
        use std::os::unix::fs::{symlink, MetadataExt};
        let d = place("private");
        let (lib, me) = (d.join("lib"), unsafe { (libc::getuid(), libc::getgid()) });
        std::fs::create_dir_all(lib.join("private/hearth-ollama/models")).unwrap();
        std::fs::write(lib.join("private/hearth-ollama/models/one"), "big").unwrap();
        symlink("private/hearth-ollama", lib.join("hearth-ollama")).unwrap();
        let own = lib.join("hearth-ollama");
        out_of_private(&own, me.0, me.1).unwrap();
        assert!(own.symlink_metadata().unwrap().is_dir() && !lib.join("private/hearth-ollama").exists());
        assert_eq!((std::fs::read_to_string(own.join("models/one")).unwrap().as_str(), own.metadata().unwrap().uid()), ("big", me.0));
        out_of_private(&own, me.0, me.1).unwrap();
        // the power went after the link was gone
        std::fs::rename(&own, lib.join("private/hearth-ollama")).unwrap();
        out_of_private(&own, me.0, me.1).unwrap();
        assert!(own.join("models/one").exists());
        // somebody's own link elsewhere stays as it is, and so does a folder that's there
        std::fs::create_dir_all(d.join("big")).unwrap();
        symlink(d.join("big"), lib.join("other")).unwrap();
        std::fs::create_dir_all(lib.join("private/other")).unwrap();
        out_of_private(&lib.join("other"), me.0, me.1).unwrap();
        assert!(lib.join("other").read_link().is_ok() && lib.join("private/other").exists());
    }
    fn scope(d: &Path) -> Scope {
        Scope { system: false, own: d.join("own"), off: d.join("off"), units: vec![d.join("etc"), d.join("usr")], logs: d.join("log"), run: d.join("run"), stamps: d.join("stamps"), ctx: units::Ctx { home: d.display().to_string(), user: "me".into(), uid: 1000, runtime: d.display().to_string(), system: false } }
    }
    fn manager(d: &Path) -> Manager {
        let (list, problems) = load(&d.join("own"));
        assert!(problems.is_empty(), "{problems:?}");
        let mut m = Manager::with(scope(d), list);
        m.env.insert("PATH".into(), "/usr/bin:/bin".into());
        m
    }
    fn until(m: &mut Manager, what: &str, f: impl Fn(&Manager) -> bool) {
        for _ in 0..500 {
            m.tick();
            if f(m) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("never: {what}; {:?}", m.log);
    }

    #[test]
    fn service_files_are_read() {
        let s = parse("beat", "# a heartbeat\nrun = /bin/sh -c \"while true; do date > /run/heartbeat; sleep 1; done\"\nrestart = always\n").unwrap();
        assert_eq!(s.run[0].argv, ["/bin/sh", "-c", "while true; do date > /run/heartbeat; sleep 1; done"]);
        assert_eq!(s.restart, Restart::Always);
        assert_eq!(s.description, "a heartbeat");
        assert_eq!(parse("x", "run = /bin/true\nrestart = never").unwrap().restart, Restart::Never);
        assert!(parse("x", "restart = always").is_err());
        assert!(parse("x", "colour = red\nrun = /bin/true").is_err());
        assert!(parse("x", "run = /bin/true\nready = soon").is_err());
        assert_eq!(words("a 'b c' \"\" d"), ["a", "b c", "", "d"]);
        assert_eq!(parse("x", "run = /bin/x\nstop-wait = 30").unwrap().stop_wait, Duration::from_secs(30));
        assert!(parse("x", "run = /bin/x\nstop-wait = soon").is_err() && parse("x", "run = /bin/x\nstop-wait = 900").is_err());
        let s = parse("nm", "run = /bin/nm\nafter = dbus, udev\nneeds = dbus.service\nready = bus org.nm\nkind = oneshot\nenv = A=b c").unwrap();
        assert_eq!((s.after, s.needs, s.ready, s.kind, s.restart), (vec!["dbus".into(), "udev".into()], vec!["dbus".into()], Ready::Bus("org.nm".into()), Kind::Oneshot, Restart::Never));
        assert_eq!(s.env, [("A".to_string(), "b c".to_string())]);
    }

    #[test]
    fn they_start_in_order_once_the_one_before_is_ready() {
        let d = place("order");
        let f = d.join("ready");
        std::fs::write(d.join("own/a-last.service"), format!("run = /bin/sh -c \"[ -e {0} ] && echo yes > {1}; sleep 60\"\nafter = z-first\n", f.display(), d.join("saw").display())).unwrap();
        std::fs::write(d.join("own/z-first.service"), format!("run = /bin/sh -c \"sleep 0.4; touch {0}; sleep 60\"\nready = path {0}\n", f.display())).unwrap();
        let mut m = manager(&d);
        m.start_all();
        assert_eq!(m.state("a-last"), State::Waiting);
        until(&mut m, "the last one", |_| d.join("saw").exists());
        assert_eq!((m.state("z-first"), m.state("a-last")), (State::On, State::On));
        m.stop_all(Duration::from_secs(5));
        assert_eq!((m.state("z-first"), m.state("a-last")), (State::Off, State::Off));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_failed_one_is_said_and_holds_nothing_up() {
        let d = place("fail");
        std::fs::write(d.join("own/bad.service"), "run = /bin/sh -c \"exit 3\"\nrestart = never\n").unwrap();
        std::fs::write(d.join("own/gone.service"), "run = /no/such/program\nrestart = never\n").unwrap();
        std::fs::write(d.join("own/later.service"), "run = /bin/sleep 60\nafter = bad, gone, not-there\n").unwrap();
        std::fs::write(d.join("own/needy.service"), "run = /bin/sleep 60\nneeds = bad\nrestart = never\nkind = simple\nafter = bad\n").unwrap();
        let mut m = manager(&d);
        m.start_all();
        until(&mut m, "later is up, bad failed", |m| m.state("later") == State::On && m.state("bad") == State::Failed && m.state("gone") == State::Failed);
        assert_eq!(m.info("bad").code, 3);
        // "bad" was On for a moment (it had started), so needy may have been too; started now, it says why not.
        m.stop_unit("needy").unwrap();
        until(&mut m, "needy is off", |m| !m.state("needy").moving());
        m.reset_failed(None);
        assert_eq!(m.state("bad"), State::Off);
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn one_that_stops_is_started_again_and_a_stopped_one_is_not() {
        let d = place("again");
        std::fs::write(d.join("own/s.service"), "run = /bin/sleep 60\n").unwrap();
        let mut m = manager(&d);
        m.start_all();
        let first = m.pid("s").unwrap();
        unsafe { libc::kill(first as i32, libc::SIGKILL) };
        until(&mut m, "again", |m| m.pid("s").is_some_and(|p| p != first));
        m.stop_unit("s").unwrap();
        until(&mut m, "off", |m| m.state("s") == State::Off);
        std::thread::sleep(Duration::from_millis(400));
        m.tick();
        assert_eq!(m.state("s"), State::Off);
        m.restart_unit("s", true).unwrap();
        assert_eq!(m.state("s"), State::Off, "try-restart leaves a stopped one alone");
        m.start_unit("s").unwrap();
        let p = m.pid("s").unwrap();
        m.restart_unit("s", false).unwrap();
        until(&mut m, "restarted", |m| m.pid("s").is_some_and(|q| q != p));
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn oneshots_run_their_steps_and_stay_done() {
        let d = place("oneshot");
        let out = d.join("out");
        std::fs::write(d.join("usr/steps.service"), format!("[Unit]\nDescription=Steps\n[Service]\nType=oneshot\nRemainAfterExit=yes\nExecStartPre=-/bin/false\nExecStart=/bin/sh -c 'echo one >> {0}'\nExecStart=/bin/sh -c 'echo two >> {0}'\nExecStop=/bin/sh -c 'echo stop >> {0}'\n", out.display())).unwrap();
        let mut m = manager(&d);
        m.start_unit("steps.service").unwrap();
        until(&mut m, "done", |m| m.state("steps") == State::Done);
        m.stop_unit("steps").unwrap();
        until(&mut m, "off", |m| m.state("steps") == State::Off);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "one\ntwo\nstop\n");
        assert!(m.start_unit("nothing").unwrap_err().contains("could not be found"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A switch in Settings that's off (the file index, the G15's screen) is asked by the service itself: off isn't an error, and a
    /// program that can't run isn't started for ever.
    #[test]
    fn a_service_asks_whether_its_wanted_and_gives_up_when_it_only_fails() {
        let d = place("check");
        let mut m = manager(&d);
        let sh = |t: &str| Exec { argv: vec!["/bin/sh".into(), "-c".into(), t.replace("DIR", &d.display().to_string())], ignore: false, full: false };
        let mut s = Service::new("wanted");
        s.autostart = false;
        s.check = vec![sh("[ -e DIR/on ]")];
        s.run = vec![sh("echo x >> DIR/ran; exec sleep 60")];
        s.restart = Restart::OnFailure;
        m.services.insert("wanted".into(), s);
        m.start_unit("wanted").unwrap();
        until(&mut m, "it isn't wanted", |m| m.state("wanted") == State::Off);
        assert!(!d.join("ran").exists());
        std::fs::write(d.join("on"), "").unwrap();
        m.start_unit("wanted").unwrap();
        until(&mut m, "it runs now", |m| m.state("wanted") == State::On && d.join("ran").exists());

        let mut s = Service::new("broken");
        s.autostart = false;
        s.run = vec![sh("echo x >> DIR/tries; exit 1")];
        s.restart = Restart::OnFailure;
        s.restart_wait = Duration::from_millis(10);
        s.tries = Some((3, Duration::from_secs(60)));
        let mut own = s.clone();
        own.name = "own-end".into();
        own.run = vec![sh("echo x >> DIR/once; exit 3")];
        own.no_restart = vec![3];
        m.services.insert("broken".into(), s);
        m.services.insert("own-end".into(), own);
        m.start_unit("broken").unwrap();
        m.start_unit("own-end").unwrap();
        until(&mut m, "both have failed for good", |m| m.state("broken") == State::Failed && m.state("own-end") == State::Failed);
        let lines = |f: &str| std::fs::read_to_string(d.join(f)).unwrap().lines().count();
        assert_eq!((lines("tries"), lines("once")), (3, 1));
        m.start_unit("broken").unwrap();
        until(&mut m, "asked for again, it's tried again", |m| lines("tries") == 6 && m.state("broken") == State::Failed);
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_timer_made_from_a_template_starts_its_own_service() {
        // Home server's apps (hearth-app@ntfy.timer): enabled, but after a restart none of them was found
        let d = place("template-timer");
        std::fs::write(d.join("usr/app@.service"), format!("[Service]\nType=oneshot\nExecStart=/bin/sh -c 'echo %i >> {}'\n", d.join("ran").display())).unwrap();
        std::fs::write(d.join("usr/app@.timer"), "[Timer]\nOnStartupSec=1s\n[Install]\nWantedBy=timers.target\n").unwrap();
        let mut m = manager(&d);
        m.enable("app@ntfy.timer", true).unwrap();
        assert!(m.start_unit("nothing@x.timer").is_err());
        m.start_all();
        assert_eq!(m.info("app@ntfy.timer").state, State::On);
        let begun = Instant::now();
        while !d.join("ran").exists() && begun.elapsed() < Duration::from_secs(8) {
            m.tick();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(std::fs::read_to_string(d.join("ran")).unwrap(), "ntfy\n");
        m.stop_all(Duration::from_secs(5));
    }

    /// The owner's laptop, Dec 31, 2026: after a sleep the Store's daily check fetched the same updates every minute.
    #[test]
    fn a_timer_goes_on_from_where_it_was_when_the_files_are_read_again() {
        let d = place("timer-again");
        std::fs::write(d.join("usr/day.service"), format!("[Service]\nType=oneshot\nExecStart=/bin/sh -c 'echo x >> {}'\n", d.join("ran").display())).unwrap();
        std::fs::write(d.join("usr/day.timer"), "[Timer]\nOnCalendar=daily\nPersistent=true\nOnStartupSec=1s\n[Install]\nWantedBy=timers.target\n").unwrap();
        let mut m = manager(&d);
        m.enable("day.timer", true).unwrap();
        m.start_all();
        let ran = || std::fs::read_to_string(d.join("ran")).unwrap_or_default().lines().count();
        until(&mut m, "it ran once", |_| ran() == 1);
        for _ in 0..3 {
            m.reload_files();
            m.start_unit("day.timer").unwrap();
            for _ in 0..10 {
                m.tick();
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        assert_eq!(ran(), 1, "it ran again because the files were read again");
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn enable_makes_systemds_links_and_hearths_own_can_be_turned_off() {
        let d = place("enable");
        std::fs::write(d.join("usr/x.service"), "[Service]\nExecStart=/bin/sleep 60\n[Install]\nWantedBy=default.target\n").unwrap();
        std::fs::write(d.join("usr/plain.service"), "[Service]\nExecStart=/bin/sleep 60\n").unwrap();
        std::fs::write(d.join("own/mine.service"), "run = /bin/sleep 60\n").unwrap();
        let mut m = manager(&d);
        assert_eq!((m.enabled("x"), m.enabled("plain"), m.enabled("mine"), m.enabled("nope")), ("disabled".into(), "static".into(), "enabled".into(), String::new()));
        m.enable("x", true).unwrap();
        m.enable("mine", false).unwrap();
        assert_eq!((m.enabled("x.service"), m.enabled("mine")), ("enabled".into(), "disabled".into()));
        assert!(m.enable("plain", true).is_err());
        m.start_all();
        assert_eq!((m.state("x"), m.state("mine")), (State::On, State::Off));
        m.enable("x", false).unwrap();
        assert_eq!(m.enabled("x"), "disabled");
        m.mask("x", true).unwrap();
        assert_eq!(m.enabled("x"), "masked");
        m.mask("x", false).unwrap();
        assert_eq!(m.enabled("x"), "disabled");
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Until Dec 26, 2026 --on-active was passed over and the program ran at once: "Restart and keep games" lost its safety net,
    /// and a charger's first change (before the rest had come) was the only one looked at.
    #[test]
    fn on_active_waits_runs_once_and_can_be_called_off() {
        let d = place("later");
        let mut m = manager(&d);
        let make = |name: &str| {
            let mut s = Service::new(name);
            s.run = vec![Exec { argv: vec!["/bin/sh".into(), "-c".into(), format!("echo x >> {}/{name}", d.display())], ignore: false, full: false }];
            s.autostart = false;
            s
        };
        let ran = |name: &str| std::fs::read_to_string(d.join(name)).unwrap_or_default().lines().count();
        m.run_later(make("plug"), Duration::from_millis(400)).unwrap();
        m.run_later(make("off"), Duration::from_millis(400)).unwrap();
        assert!(m.run_later(make("plug"), Duration::from_millis(400)).is_err(), "one name, one wait");
        assert!(m.run_now(make("plug")).is_err());
        assert_eq!(m.info("plug.timer").state, State::On);
        assert!(m.soonest().unwrap() <= Duration::from_millis(400));
        m.stop_unit("off.timer").unwrap();
        m.tick();
        assert_eq!(ran("plug"), 0, "not before its time");
        until(&mut m, "it runs", |_| ran("plug") == 1);
        std::thread::sleep(Duration::from_millis(500));
        m.tick();
        assert_eq!((ran("plug"), ran("off"), m.soonest()), (1, 0, None));
        until(&mut m, "it's over", |m| m.state("plug") == State::Off);
        m.run_later(make("plug"), Duration::ZERO).unwrap();
        until(&mut m, "again, for the next charger", |_| ran("plug") == 2);
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn notify_makes_it_ready() {
        let d = place("notify");
        std::fs::write(d.join("own/n.service"), "run = /usr/bin/python3 -c \"import os,socket,time; time.sleep(0.3); s=socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM); s.sendto(b'READY=1', os.environ['NOTIFY_SOCKET']); time.sleep(60)\"\nready = notify\n").unwrap();
        let mut m = manager(&d);
        m.start_all();
        assert_eq!(m.state("n"), State::Starting);
        until(&mut m, "ready", |m| m.state("n") == State::On);
        m.stop_all(Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_service_that_broke_is_an_error() {
        use hearth_log::Level;
        for (l, level) in [("wifi stopped (exit status: 1); starting it again in 250 ms", Level::Error), ("polkit stopped (signal: 11 (SIGSEGV))", Level::Error), ("zram stopped (exit status: 0)", Level::Info),
                           ("stopped login", Level::Info), ("couldn't start x: no such file", Level::Error), ("x: exit status: 1; it stopped 5 times in a short while, so it isn't started again", Level::Error), ("network is ready", Level::Info)] {
            assert_eq!(how_serious(l), level, "{l}");
        }
    }

    #[test]
    fn big_logs_are_put_aside() {
        let d = place("rotate");
        let l = d.join("log/a.log");
        std::fs::write(&l, vec![b'x'; 5000]).unwrap();
        std::fs::write(d.join("log/small.log"), "hi").unwrap();
        rotate(&d.join("log"), 4096);
        assert_eq!(std::fs::metadata(&l).unwrap().len(), 0);
        assert_eq!(std::fs::metadata(d.join("log/a.log.1")).unwrap().len(), 5000);
        assert!(!d.join("log/small.log.1").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
