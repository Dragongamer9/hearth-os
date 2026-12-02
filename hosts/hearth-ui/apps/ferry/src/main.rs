//! Ferry (rustyfiles board 5, docs/mockups/files-rustyfiles/files-rustyfiles-5-ferry.png, checklist
//! docs/mockups/checklists/files-rustyfiles.md): send files and folders to Hearth Files on your other devices on the same
//! network, the way AirDrop does; encrypted device to device, no account, no server; off until you turn it on. Built
//! on Nearby Share's library (LocalSend's open protocol: HTTPS with each device's own certificate), so a phone or PC
//! with LocalSend can send too.
//!
//!   hearth-ferry serve        the receiver (its user service, hearth-ferry.service, while Ferry is on): this PC on the
//!                             network, the card when a device wants to send ("… wants to send you N files": Decline,
//!                             Accept once, Accept and pair), and the socket Hearth Files talks to
//!   hearth-ferry on | off     Hearth Files' switch: the user service on or off; the firewall's port opened once, through
//!                             hearth-admin with your admin password (a rule that stays, local network only)
//!   hearth-ferry ask JSON     one request to the running receiver (peers, send, status, set): its answer as JSON
//!
//! Settings (~/.config/hearth/ferry/ferry.json, through appfile: atomic, a .bak kept, merged): "on", "who" ("ask":
//! paired devices straight away, anyone else asks first; "paired": only paired devices), "firewall" (opened once).
//! Paired devices and this PC's name are Nearby Share's own settings.json in the same folder.

use hearth_nearby::service::{self, lock, Options, Service};
use hearth_nearby::{appfile, send};
use hearth_ui::ui::{t, tb, Kind};
use hearth_ui::{app, Pal};
use iced::widget::{column, container, row, Space};
use iced::{window, Element, Length, Subscription, Task};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

/// Ferry's port: Nearby Share's (LocalSend's) 53317, or the next free one.
const PORT: u16 = hearth_nearby::DEFAULT_PORT;

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}
fn dir() -> PathBuf {
    home().join(".config/hearth/ferry")
}
fn settings_file() -> PathBuf {
    dir().join("ferry.json")
}
pub fn socket() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("hearth-ferry.sock")
}
fn settings() -> Value {
    appfile::read_json(&settings_file()).unwrap_or_else(|| json!({}))
}
fn set(k: &str, v: Value) -> Result<(), String> {
    let k = k.to_string();
    if let Some(d) = settings_file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // merged with what's there (a file that didn't read is never replaced by defaults: appfile keeps it)
    appfile::update(&settings_file(), move |cur| {
        let mut m = cur.and_then(|c| c.as_object().cloned()).unwrap_or_default();
        m.insert(k, v);
        (Some(Value::Object(m)), ())
    })
    .map_err(|e| e.to_string())
}

/// The four-digit pairing code of a device's certificate (both screens show the same one: the sender's own, and the
/// one the receiver saw), so you can tell it's really that device.
pub fn code(fp: &str) -> String {
    let h: String = fp.chars().filter(|c| c.is_ascii_hexdigit()).take(8).collect();
    let n = u32::from_str_radix(&h, 16).unwrap_or(0) % 10000;
    format!("{:04}", n)
}

// ------------------------------------------------------------------ the receiver

static SVC: OnceLock<Arc<Service>> = OnceLock::new();
static EVENTS: OnceLock<Mutex<Option<futures::channel::mpsc::UnboundedReceiver<Value>>>> = OnceLock::new();
static TX: OnceLock<futures::channel::mpsc::UnboundedSender<Value>> = OnceLock::new();

/// What's being sent from this PC (Hearth Files' status bar asks for it).
#[derive(Default)]
struct Sending {
    to: String,
    sent: u64,
    total: u64,
    speed: f64,
    at: Option<Instant>,
    done: Option<Value>,
}
static SENDING: Mutex<Option<Sending>> = Mutex::new(None);

fn emit(ev: &str, v: Value) {
    match ev {
        "send-progress" => {
            let mut g = SENDING.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(s) = g.as_mut() {
                let sent = v["sent"].as_u64().unwrap_or(0);
                if let Some(at) = s.at {
                    let dt = at.elapsed().as_secs_f64();
                    if dt > 0.05 {
                        let now = (sent.saturating_sub(s.sent)) as f64 / dt;
                        s.speed = if s.speed == 0.0 { now } else { s.speed * 0.7 + now * 0.3 };
                    }
                }
                s.sent = sent;
                s.total = v["total"].as_u64().unwrap_or(s.total);
                s.at = Some(Instant::now());
            }
        }
        "send-done" => {
            if let Some(s) = SENDING.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
                s.done = Some(v.clone());
            }
        }
        _ => {}
    }
    if let Some(tx) = TX.get() {
        let _ = tx.unbounded_send(json!({"ev": ev, "v": v}));
    }
}

/// One request from Hearth Files.
fn answer(req: &Value) -> Value {
    let Some(svc) = SVC.get() else { return json!({"ok": false, "error": "Ferry is starting"}) };
    match req["cmd"].as_str().unwrap_or("") {
        "peers" => {
            let snap = svc.snapshot();
            let devices: Vec<Value> = snap["devices"].as_array().cloned().unwrap_or_default().iter()
                .map(|d| json!({"id": d["fingerprint"], "name": d["alias"], "paired": d["trusted"], "kind": d["typeLabel"]}))
                .collect();
            json!({"ok": true, "on": true, "name": snap["alias"], "code": code(&svc.id.fingerprint), "devices": devices})
        }
        "send" => {
            let to = req["to"].as_str().unwrap_or("");
            let paths: Vec<PathBuf> = req["paths"].as_array().cloned().unwrap_or_default().iter().filter_map(|p| p.as_str().map(PathBuf::from)).collect();
            let d = lock(&svc.devices).values().find(|d| d.fingerprint.eq_ignore_ascii_case(to)).cloned();
            let Some(d) = d else { return json!({"ok": false, "error": "That device isn't nearby any more"}) };
            if paths.is_empty() {
                return json!({"ok": false, "error": "Nothing to send"});
            }
            let target = send::Target { ip: d.ip, port: d.port, https: d.https, fingerprint: Some(d.fingerprint.clone()), alias: d.alias.clone() };
            *SENDING.lock().unwrap_or_else(|p| p.into_inner()) = Some(Sending { to: d.alias.clone(), at: Some(Instant::now()), ..Default::default() });
            let svc = svc.clone();
            let r = RT.get().map(|rt| rt.block_on(async move { send::start(svc, target, send::What::Files(paths), None) }));
            match r {
                Some(Ok(())) => json!({"ok": true, "code": code(&SVC.get().map(|s| s.id.fingerprint.clone()).unwrap_or_default())}),
                Some(Err(e)) => json!({"ok": false, "error": e}),
                None => json!({"ok": false, "error": "Ferry is starting"}),
            }
        }
        "status" => {
            let g = SENDING.lock().unwrap_or_else(|p| p.into_inner());
            match g.as_ref() {
                Some(s) => json!({"ok": true, "sending": {"to": s.to, "sent": s.sent, "total": s.total, "speed": s.speed, "done": s.done}}),
                None => json!({"ok": true, "sending": null}),
            }
        }
        "cancel" => {
            send::cancel(svc);
            json!({"ok": true})
        }
        "name" => match svc.set_alias(req["name"].as_str().unwrap_or("")) {
            Ok(()) => json!({"ok": true}),
            Err(e) => json!({"ok": false, "error": e}),
        },
        _ => json!({"ok": false, "error": "unknown"}),
    }
}

static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// The socket Hearth Files talks to: one JSON line in, one JSON line out (only this user can open it).
fn serve_socket() {
    let p = socket();
    let _ = std::fs::remove_file(&p);
    let Ok(l) = std::os::unix::net::UnixListener::bind(&p) else { return };
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    for c in l.incoming().flatten() {
        std::thread::spawn(move || {
            let mut line = String::new();
            let mut r = BufReader::new(&c);
            if r.read_line(&mut line).is_err() {
                return;
            }
            let req: Value = serde_json::from_str(line.trim()).unwrap_or(Value::Null);
            let a = answer(&req);
            let mut w = &c;
            let _ = writeln!(w, "{a}");
        });
    }
}

// ------------------------------------------------------------------ the card ("… wants to send you N files")

struct App {
    p: Pal,
    ask: Option<Value>,
    win: Option<window::Id>,
}

#[derive(Debug, Clone)]
enum Msg {
    Ev(Value),
    Decide(u8),
    Opened(window::Id),
    Closed(window::Id),
    Theme,
}

fn boot() -> (App, Task<Msg>) {
    (App { p: hearth_ui::theme::load(), ask: None, win: None }, Task::none())
}

fn words_size(b: u64) -> String {
    hearth_ui::ui::bytes(b as f64)
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Ev(v) => match v["ev"].as_str().unwrap_or("") {
            "request" => {
                let r = v["v"].clone();
                // Who can send to you: "paired" means only paired devices (they never get here: they're let in)
                if settings()["who"] == "paired" {
                    if let Some(s) = SVC.get() {
                        let _ = s.decide(false, None, false);
                    }
                    return Task::none();
                }
                a.ask = Some(r);
                if a.win.is_none() {
                    let mut s = app::window("hearth-ferry", (640.0, 170.0), (520.0, 150.0));
                    s.resizable = false;
                    s.level = window::Level::AlwaysOnTop;
                    let (id, open) = window::open(s);
                    a.win = Some(id);
                    return open.map(Msg::Opened);
                }
            }
            "request-gone" | "declined" | "receiving" | "cancelled" => {
                a.ask = None;
                if let Some(id) = a.win.take() {
                    return window::close(id);
                }
            }
            _ => {}
        },
        Msg::Decide(k) => {
            if let Some(s) = SVC.get() {
                let _ = s.decide(k > 0, None, k == 2);
            }
            a.ask = None;
            if let Some(id) = a.win.take() {
                return window::close(id);
            }
        }
        Msg::Opened(_) => {}
        Msg::Closed(id) => {
            if a.win == Some(id) {
                a.win = None;
                // closed without an answer: no
                if a.ask.take().is_some() {
                    if let Some(s) = SVC.get() {
                        let _ = s.decide(false, None, false);
                    }
                }
            }
        }
        Msg::Theme => a.p = hearth_ui::theme::load(),
    }
    Task::none()
}

fn view(a: &App, _id: window::Id) -> Element<'_, Msg> {
    let p = a.p;
    let Some(r) = &a.ask else { return container(Space::new()).into() };
    let from = r["from"].as_str().unwrap_or("A device");
    let n = r["count"].as_u64().unwrap_or(0);
    let files = r["files"].as_array().cloned().unwrap_or_default();
    let first = files.first().and_then(|f| f["name"].as_str()).unwrap_or("").to_string();
    let what = if n > 1 { format!("{first} and {} more", n - 1) } else { first };
    let fp = r["certFingerprint"].as_str().or(r["claimedFingerprint"].as_str()).unwrap_or("");
    let c = code(fp).chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
    let icon = container(t("💻", 26.0, p.text)).center(Length::Fixed(52.0)).style(hearth_ui::ui::boxed(Pal::mix(p.panel, p.text, 0.12), 10.0, None));
    let head = row![
        icon,
        column![
            tb(format!("{from} wants to send you {n} file{}", if n == 1 { "" } else { "s" }), 16.0, p.text),
            row![t(format!("{what} · {} · pairing code ", words_size(r["total"].as_u64().unwrap_or(0))), 13.0, p.muted), tb(c, 13.0, p.text)],
        ]
        .spacing(3.0)
    ]
    .spacing(14.0)
    .align_y(iced::Center);
    let buttons = row![
        Space::new().width(Length::Fill),
        hearth_ui::ui::btn(&p, "Decline", Kind::Normal, false, Some(Msg::Decide(0))),
        hearth_ui::ui::btn(&p, "Accept once", Kind::Normal, false, Some(Msg::Decide(1))),
        hearth_ui::ui::btn(&p, "Accept and pair", Kind::Primary, false, Some(Msg::Decide(2))),
    ]
    .spacing(10.0);
    container(column![head, buttons].spacing(18.0)).padding(22.0).width(Length::Fill).height(Length::Fill).style(hearth_ui::ui::boxed(p.panel, 0.0, Some((p.line, 1.0)))).into()
}

fn events() -> impl futures::Stream<Item = Value> {
    let rx = EVENTS.get().and_then(|m| m.lock().ok().and_then(|mut g| g.take()));
    match rx {
        Some(rx) => futures::stream::StreamExt::boxed(rx),
        None => futures::stream::StreamExt::boxed(futures::stream::pending()),
    }
}

fn subscription(_a: &App) -> Subscription<Msg> {
    Subscription::batch([
        Subscription::run(events).map(Msg::Ev),
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        window::close_events().map(Msg::Closed),
    ])
}

fn serve() -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("hearth-ferry: {e}");
            return 1;
        }
    };
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = TX.set(tx);
    let _ = EVENTS.set(Mutex::new(Some(rx)));
    let opts = Options { port: PORT, alias: None, dest: hearth_nearby::downloads_dir(), home: dir(), answer: None, firewall: false, discovery: true };
    let svc = match rt.block_on(service::start(opts, Arc::new(emit))) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("hearth-ferry: {e}");
            return 1;
        }
    };
    let _ = SVC.set(svc);
    let _ = RT.set(rt);
    std::thread::spawn(serve_socket);
    let r = iced::daemon(boot, update, view).title(|_: &App, _| "Ferry".to_string()).subscription(subscription).theme(|a: &App, _| app::iced_theme(&a.p)).run();
    if let Some(s) = SVC.get() {
        s.shutdown();
    }
    if r.is_ok() { 0 } else { 1 }
}

// ------------------------------------------------------------------ on and off (Hearth Files' switch)

fn unit_file() -> PathBuf {
    home().join(".config/systemd/user/hearth-ferry.service")
}

fn turn(on: bool) -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if on {
        let unit = format!(
            "[Unit]\nDescription=Ferry: Hearth Files' sending between your devices\nAfter=graphical-session.target\nPartOf=graphical-session.target\n\n[Service]\nExecStart={} serve\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=graphical-session.target\n",
            exe.display()
        );
        if let Some(d) = unit_file().parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(unit_file(), unit).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("systemctl").args(["--user", "daemon-reload"]).status();
        let ok = std::process::Command::new("systemctl").args(["--user", "enable", "--now", "hearth-ferry.service"]).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return Err("Ferry couldn't start".into());
        }
        set("on", json!(true))?;
        // the firewall: its port opened once, for local devices only (your admin password, once)
        let mut fw = settings()["firewall"] == true;
        if !fw {
            let admin = "/usr/libexec/nimbus/hearth-admin";
            if std::path::Path::new(admin).exists() {
                let req = json!({"port": format!("{}", PORT), "proto": "both", "from": "local", "label": "Ferry (Hearth Files)"}).to_string();
                let out = std::process::Command::new("pkexec").args([admin, "firewall-allow"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().and_then(|mut c| {
                    if let Some(mut i) = c.stdin.take() {
                        let _ = i.write_all(req.as_bytes());
                    }
                    c.wait_with_output()
                });
                fw = out.map(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).contains("error:")).unwrap_or(false);
            }
            if fw {
                set("firewall", json!(true))?;
            }
        }
        Ok(json!({"ok": true, "on": true, "firewall": fw}))
    } else {
        let _ = std::process::Command::new("systemctl").args(["--user", "disable", "--now", "hearth-ferry.service"]).status();
        set("on", json!(false))?;
        Ok(json!({"ok": true, "on": false}))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("serve") => serve(),
        Some(w @ ("on" | "off")) => match turn(w == "on") {
            Ok(v) => {
                println!("{v}");
                0
            }
            Err(e) => {
                println!("{}", json!({"ok": false, "error": e}));
                1
            }
        },
        Some("who") => match set("who", json!(args.get(1).cloned().unwrap_or_else(|| "ask".into()))) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Some("settings") => {
            println!("{}", settings());
            0
        }
        _ => {
            eprintln!("usage: hearth-ferry serve | on | off | who ask|paired | settings");
            2
        }
    };
    std::process::exit(code);
}
