//! Ferry in Hearth Files (rustyfiles board 5, docs/mockups/files-rustyfiles/files-rustyfiles-5-ferry.png): right-click
//! › Send with Ferry › Nearby (paired / new), Settings › Ferry (the switch, off until you turn it on; this PC's name;
//! the firewall opened once with your admin password; Who can send to you) and the sending in the status bar ("↑ Ferry:
//! sending to ROG Ally · 61% · 38 MB/s"). The work is hearth-ferry's (apps/ferry, on Nearby Share): its receiver runs as
//! a user service while Ferry is on, and Files asks it through its socket. Found beside Files' own program (the Store's
//! copy), then on the PATH.

use crate::app::{App, Msg, Overlay};
use hearth_ui::ui::{self, btn, t1, tb, ts, Kind};
use iced::widget::{column, container, row, text_input, Space};
use iced::{Element, Length, Task};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

pub fn program() -> Option<PathBuf> {
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        let p = dir.join("hearth-ferry");
        if p.is_file() {
            return Some(p);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join("hearth-ferry")).find(|p| p.is_file())
}

fn socket() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("hearth-ferry.sock")
}

/// One request to the running receiver; Null when Ferry isn't on (or isn't answering).
pub fn ask(req: Value) -> Value {
    let Ok(s) = std::os::unix::net::UnixStream::connect(socket()) else { return Value::Null };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let mut w = &s;
    if writeln!(w, "{req}").is_err() {
        return Value::Null;
    }
    let mut line = String::new();
    let _ = BufReader::new(&s).read_line(&mut line);
    serde_json::from_str(line.trim()).unwrap_or(Value::Null)
}

/// Ferry's own settings ("on", "who", "firewall"), read through hearth-ferry (it owns the file).
fn settings() -> Value {
    let p = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".config/hearth/ferry/ferry.json");
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}))
}

/// The dialog's state.
#[derive(Debug, Clone, Default)]
pub struct Ferry {
    pub on: bool,
    pub name: String,
    pub who: String,
    pub firewall: bool,
    pub busy: bool,
    pub note: String,
}

#[derive(Debug, Clone)]
pub enum FMsg {
    Open,
    Close,
    Switch,
    Switched(Value),
    Name(String),
    SaveName,
    Change,
    /// what's being sent (the status bar), every second while something goes
    Tick,
    Status(Value),
}

/// "Send with Ferry ▸": the devices nearby, paired first; Ferry off: turning it on.
pub fn nearby_menu(a: &mut App) {
    let v = ask(json!({"cmd": "peers"}));
    let mut items: Vec<crate::app::MenuItem> = vec![crate::app::MenuItem::heading("Nearby")];
    let mut devs: Vec<Value> = v["devices"].as_array().cloned().unwrap_or_default();
    devs.sort_by_key(|d| (d["paired"] != true, d["name"].as_str().unwrap_or("").to_lowercase()));
    for d in &devs {
        items.push(crate::app::MenuItem::new(&format!("ferry-to:{}", d["id"].as_str().unwrap_or("")), d["name"].as_str().unwrap_or("A device")).key(if d["paired"] == true { "paired" } else { "new" }));
    }
    if v.is_null() {
        items.push(crate::app::MenuItem::new("ferry-settings", "Turn on Ferry…"));
    } else if devs.is_empty() {
        items.push(crate::app::MenuItem::new("ferry-settings", "No devices nearby yet · Ferry settings…"));
    } else {
        items.push(crate::app::MenuItem::sep());
        items.push(crate::app::MenuItem::new("ferry-settings", "Ferry settings…"));
    }
    a.overlay = Some(Overlay::Menu(crate::app::Menu { title: "Send with Ferry".into(), items, at: a.cursor, sel: 0, short: false, width: 280.0 }));
}

/// Sends what's picked (or the item the menu was on) to a device.
pub fn send_to(a: &mut App, id: &str, paths: Vec<String>) -> Task<Msg> {
    let paths: Vec<String> = paths.into_iter().filter(|p| p.starts_with('/')).collect();
    if paths.is_empty() {
        return a.say("Pick files or folders to send", true);
    }
    let r = ask(json!({"cmd": "send", "to": id, "paths": paths}));
    if r["ok"] == true {
        a.ferry_watch = true;
        a.ferry_line = format!("↑ Ferry: asking… · your pairing code {}", r["code"].as_str().unwrap_or(""));
        Task::none()
    } else {
        a.say(r["error"].as_str().unwrap_or("Ferry isn't on: turn it on in Ferry settings"), true)
    }
}

fn speed(b: f64) -> String {
    format!("{}/s", hearth_ui::ui::bytes(b))
}

pub fn update(a: &mut App, m: FMsg) -> Task<Msg> {
    match m {
        FMsg::Open => {
            let s = settings();
            let v = ask(json!({"cmd": "peers"}));
            a.ferry = Some(Ferry {
                on: !v.is_null(),
                name: v["name"].as_str().map(str::to_string).unwrap_or_else(hearth_name),
                who: s["who"].as_str().unwrap_or("ask").to_string(),
                firewall: s["firewall"] == true,
                busy: false,
                note: String::new(),
            });
            a.overlay = Some(Overlay::Ferry);
        }
        FMsg::Close => {
            a.ferry = None;
            a.overlay = None;
        }
        FMsg::Switch => {
            let Some(f) = a.ferry.as_mut() else { return Task::none() };
            let Some(prog) = program() else {
                f.note = "Ferry isn't installed with this Hearth Files yet: update Hearth Files in the Hearth Store.".into();
                return Task::none();
            };
            f.busy = true;
            let on = !f.on;
            // on its own thread: turning it on may wait for the admin password (the firewall, once)
            let (tx, rx) = futures::channel::oneshot::channel::<Value>();
            let _ = std::thread::Builder::new().name("files-ferry".into()).spawn(move || {
                let out = std::process::Command::new(prog).arg(if on { "on" } else { "off" }).output();
                let v = out.ok().and_then(|o| serde_json::from_slice::<Value>(String::from_utf8_lossy(&o.stdout).trim().as_bytes()).ok()).unwrap_or_else(|| json!({"ok": false, "error": "Ferry didn't answer"}));
                let _ = tx.send(v);
            });
            return Task::perform(async move { rx.await.unwrap_or(Value::Null) }, |v| Msg::Ferry(FMsg::Switched(v)));
        }
        FMsg::Switched(v) => {
            if let Some(f) = a.ferry.as_mut() {
                f.busy = false;
                if v["ok"] == true {
                    f.on = v["on"] == true;
                    if v["on"] == true {
                        f.firewall = f.firewall || v["firewall"] == true;
                        f.note = if f.firewall { String::new() } else { "The firewall wasn't opened (no admin password given): other devices may not see this PC.".into() };
                    }
                } else {
                    f.note = v["error"].as_str().unwrap_or("That didn't work").to_string();
                }
            }
        }
        FMsg::Name(n) => {
            if let Some(f) = a.ferry.as_mut() {
                f.name = n;
            }
        }
        FMsg::SaveName => {
            if let Some(f) = a.ferry.as_mut() {
                let r = ask(json!({"cmd": "name", "name": f.name}));
                f.note = if r["ok"] == true { "Saved: your other devices see the new name.".into() } else { r["error"].as_str().unwrap_or("Turn Ferry on first").to_string() };
            }
        }
        FMsg::Change => {
            if let Some(f) = a.ferry.as_mut() {
                let next = if f.who == "paired" { "ask" } else { "paired" };
                if let Some(prog) = program() {
                    let ok = std::process::Command::new(prog).args(["who", next]).status().map(|s| s.success()).unwrap_or(false);
                    if ok {
                        f.who = next.into();
                    }
                }
            }
        }
        FMsg::Tick => {
            return Task::perform(async { ask(json!({"cmd": "status"})) }, |v| Msg::Ferry(FMsg::Status(v)));
        }
        FMsg::Status(v) => {
            let s = &v["sending"];
            if s.is_null() {
                a.ferry_watch = false;
                a.ferry_line.clear();
            } else if !s["done"].is_null() {
                let d = &s["done"];
                a.ferry_watch = false;
                a.ferry_line.clear();
                let words = if d["ok"] == true { format!("Sent to {}", d["to"].as_str().unwrap_or("")) } else { d["error"].as_str().unwrap_or("It wasn't sent").to_string() };
                return a.say(&words, d["ok"] != true);
            } else {
                let (sent, total) = (s["sent"].as_u64().unwrap_or(0), s["total"].as_u64().unwrap_or(0));
                a.ferry_line = if total == 0 {
                    format!("↑ Ferry: waiting for {} to accept", s["to"].as_str().unwrap_or(""))
                } else {
                    format!("↑ Ferry: sending to {} · {}% · {}", s["to"].as_str().unwrap_or(""), sent * 100 / total.max(1), speed(s["speed"].as_f64().unwrap_or(0.0)))
                };
            }
        }
    }
    Task::none()
}

fn hearth_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|s| s.trim().to_string()).unwrap_or_else(|_| "this PC".into())
}

fn card<'a>(p: &hearth_ui::Pal, c: iced::widget::Column<'a, Msg>) -> Element<'a, Msg> {
    container(c.spacing(4.0)).padding(16.0).width(Length::Fill).style(ui::boxed(hearth_ui::Pal::mix(p.panel, p.text, 0.03), p.r(10.0), Some((p.line, 1.0)))).into()
}

/// Settings › Ferry (board 5).
pub fn dialog(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let Some(f) = a.ferry.as_ref() else { return Space::new().into() };
    let fm = Msg::Ferry;
    let about = format!("This PC shows up as \"{}\" to your other devices. Hearth opens its port in the firewall the first time (your admin password, once).", f.name);
    let sw = crate::search_all::switch(&p, f.on, fm(FMsg::Switch));
    let ferry = card(&p, column![row![column![tb("Ferry", 16.0, p.text), t1(about, 13.5, p.muted)].spacing(4.0).width(Length::Fill), sw].spacing(16.0).align_y(iced::Center)]);
    let who = if f.who == "paired" { "Only paired devices" } else { "Paired straight away · anyone else asks first" };
    let who_card = card(&p, column![row![column![tb("Who can send to you", 16.0, p.text), t1(who, 13.5, p.muted)].spacing(4.0).width(Length::Fill), btn(&p, "Change…", Kind::Normal, false, Some(fm(FMsg::Change)))].spacing(16.0).align_y(iced::Center)]);
    let name = card(&p, column![
        tb("This PC's name", 15.0, p.text),
        row![text_input("Its name", &f.name).on_input(|s| Msg::Ferry(FMsg::Name(s))).on_submit(Msg::Ferry(FMsg::SaveName)).size(14.0).padding(8.0), btn(&p, "Save", Kind::Normal, false, Some(fm(FMsg::SaveName)))].spacing(8.0).align_y(iced::Center),
    ]);
    let mut c = column![ts("Settings › Ferry", 22.0, p.text), ferry, who_card, name].spacing(12.0).width(Length::Fixed(560.0));
    if !f.note.is_empty() {
        c = c.push(t1(f.note.clone(), 13.0, p.muted));
    }
    c = c.push(t1("Sending is encrypted device to device (each device's own certificate), with no server and no account. Works with phones and PCs running LocalSend too.", 12.5, p.muted));
    c = c.push(row![Space::new().width(Length::Fill), btn(&p, "Close", Kind::Primary, false, Some(fm(FMsg::Close)))]);
    ui::dialog_box(&p, 600.0, c)
}
