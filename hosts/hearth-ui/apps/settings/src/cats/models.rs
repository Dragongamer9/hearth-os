//! Hearth › AI › Model storage (red flag 24: under Hearth's AI section; Mantel's SetAIModels.qml is the same page;
//! docs/MODEL-STORAGE.md). Your own copy of every AI model Hearth downloads, in your own private Cloudflare R2 bucket
//! (the owner, Dec 20, 2026). Every AI part asks it first and checks each file against the hash its maker published;
//! when your bucket can't help, the file comes from its maker as before and this page says why (red flags 20 and 22).
//!
//! Reads `hearth_model_store.py status` when the page opens (Connected is a live listing of your bucket, red flag 18),
//! and every 3 s only while an upload runs (nothing at rest, red flag 19). Changes are the helper's own commands:
//! connect (endpoint, bucket and your key on its stdin, never on a command line; the key goes to the system's password
//! store), test, remove, set keepUploading on|off (off until you turn it on), upload-all, upload-stop. Opening the page
//! writes nothing (red flag 9).

use crate::cats::pers::kit;
use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{Kind, G};
use iced::widget::{row, Column, Space};
use iced::{Element, Length, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["ai-models"];
const HELPER: &str = "hearth_model_store.py";

#[derive(Default)]
pub struct State {
    pub st: Option<Value>,
    pub err: String,
    pub msg: String,
    pub bad: bool,
    pub busy: bool,
    pub editing: bool,
    pub endpoint: String,
    pub bucket: String,
    pub access: String,
    pub secret: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Status(run::Output),
    Again,
    Tick,
    Edit,
    Cancel,
    Endpoint(String),
    Bucket(String),
    Access(String),
    Secret(String),
    Connect,
    Connected(run::Output),
    Test,
    Remove,
    Keep(bool),
    Upload,
    Stop,
    /// Your picture models from your bucket onto this PC (hearth_model_store.py pictures-restore)
    Restore,
    Did(run::Output, &'static str),
}

fn status() -> Task<Msg> {
    Task::perform(kit::run_in(kit::job_t(HELPER, &["status"], 60), String::new()), Msg::Status)
}

fn act(args: &'static [&'static str], said: &'static str) -> Task<Msg> {
    Task::perform(kit::run_in(kit::job_t(HELPER, args, 60), String::new()), move |o| Msg::Did(o, said))
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.err.clear();
    st.msg.clear();
    status()
}

/// The upload job is running (the page reads again every 3 s only then).
pub fn uploading(v: &Value) -> bool {
    v["upload"]["running"] == true
}

/// "1.2 GB", "340 MB": decimal, as Cloudflare bills.
pub fn gb(bytes: f64) -> String {
    let g = bytes / 1e9;
    if g >= 100.0 {
        format!("{} GB", g.round())
    } else if g >= 1.0 {
        format!("{g:.1} GB")
    } else {
        format!("{} MB", (bytes / 1e6).round())
    }
}

/// The endpoint short enough for a row at any scale: "d1a034….r2.cloudflarestorage.com" (the account id is 32
/// characters with no place to wrap).
pub fn short_endpoint(e: &str) -> String {
    let host = e.trim_start_matches("https://").trim_start_matches("http://");
    match host.split_once('.') {
        Some((acct, rest)) if acct.len() > 10 && acct.is_ascii() => format!("{}….{rest}", &acct[..6]),
        _ => host.to_string(),
    }
}

pub fn usd(v: &Value) -> String {
    format!("${:.2}", v.as_f64().unwrap_or(0.0))
}

/// The cost line: now, and from Cloudflare's March 15, 2027 price.
pub fn cost_words(st: &Value) -> String {
    let s = &st["stored"];
    format!(
        "About {} a month ({} per GB after the first {} GB, which are free; downloads from R2 cost nothing). From March 15, 2027 Cloudflare charges {} per GB: about {} a month",
        usd(&s["costMonth"]),
        format!("${:.3}", st["pricePerGbMonth"].as_f64().unwrap_or(0.015)),
        st["freeGb"].as_f64().unwrap_or(10.0),
        format!("${:.4}", st["pricePerGbMonth2027"].as_f64().unwrap_or(0.0185)),
        usd(&s["costMonth2027"])
    )
}

pub fn update(_sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Status(o) => {
            match kit::answer(&o) {
                Ok(v) if v.is_object() => {
                    if v["setUp"] != true {
                        st.editing = true;
                    }
                    if st.bucket.is_empty() {
                        st.bucket = v["bucket"].as_str().unwrap_or("hearth-models").to_string();
                    }
                    st.st = Some(v);
                    st.err.clear();
                }
                Ok(_) => st.err = "Model storage didn't answer".into(),
                Err(e) => st.err = e,
            }
        }
        Msg::Again => {
            st.err.clear();
            st.msg.clear();
            return status();
        }
        Msg::Tick => {
            if !st.busy {
                return status();
            }
        }
        Msg::Edit => {
            st.editing = true;
            if let Some(v) = &st.st {
                st.endpoint = v["endpoint"].as_str().unwrap_or("").to_string();
                st.bucket = v["bucket"].as_str().unwrap_or("hearth-models").to_string();
            }
        }
        Msg::Cancel => st.editing = false,
        Msg::Endpoint(t) => st.endpoint = t,
        Msg::Bucket(t) => st.bucket = t,
        Msg::Access(t) => st.access = t,
        Msg::Secret(t) => st.secret = t,
        Msg::Connect => {
            st.busy = true;
            let input = json!({
                "endpoint": st.endpoint.trim(),
                "bucket": if st.bucket.trim().is_empty() { "hearth-models" } else { st.bucket.trim() },
                "accessKeyId": st.access.trim(),
                "secretAccessKey": st.secret.trim(),
            })
            .to_string();
            return Task::perform(kit::run_in(kit::job_t(HELPER, &["connect"], 60), input), Msg::Connected);
        }
        Msg::Connected(o) => {
            st.busy = false;
            st.access.clear();
            st.secret.clear();
            match kit::answer(&o) {
                Ok(v) if v["ok"] == true => {
                    st.editing = false;
                    st.msg = "Connected ✓ Your key is in the system's password store".into();
                    st.bad = false;
                }
                Ok(v) => {
                    st.msg = format!("Saved, but it didn't connect: {}. Fix it and press Connect again", v["why"].as_str().unwrap_or("no answer"));
                    st.bad = true;
                }
                Err(e) => {
                    st.msg = e;
                    st.bad = true;
                }
            }
            return status();
        }
        Msg::Test => {
            st.busy = true;
            return Task::perform(kit::run_in(kit::job_t(HELPER, &["test"], 60), String::new()), |o| Msg::Did(o, "test"));
        }
        Msg::Remove => {
            st.busy = true;
            return act(&["remove"], "Removed: every model comes from its own source again");
        }
        Msg::Keep(on) => {
            st.busy = true;
            return if on { act(&["set", "keepUploading", "on"], "New models go to your bucket ✓") } else { act(&["set", "keepUploading", "off"], "New models stay on this PC only") };
        }
        Msg::Upload => {
            st.busy = true;
            return act(&["upload-all"], "Uploading in the background: you can close Settings");
        }
        Msg::Restore => {
            st.busy = true;
            return act(&["pictures-restore"], "Putting your picture models on this PC in the background ✓");
        }
        Msg::Stop => {
            st.busy = true;
            return act(&["upload-stop"], "Stopping: what was sent stays");
        }
        Msg::Did(o, said) => {
            st.busy = false;
            match kit::answer(&o) {
                Ok(v) if said == "test" => {
                    st.bad = v["ok"] != true;
                    st.msg = format!("{}{}", v["why"].as_str().unwrap_or(""), if st.bad { "" } else { " ✓" });
                }
                Ok(_) => {
                    st.msg = said.into();
                    st.bad = false;
                }
                Err(e) => {
                    st.msg = e;
                    st.bad = true;
                }
            }
            return status();
        }
    }
    Task::none()
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "ai-models" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.models;
    let mut c = Column::new().spacing(10.0);
    c = c.push(note(&p, "Your own copy of every AI model Hearth downloads, in your own private Cloudflare R2 bucket. Hearth's AI asks your bucket first, so models come back fast and stay there even if a maker takes them down. Every file is still checked against the hash its maker published, and when your bucket can't help, it comes from its maker as before.", false));
    c = c.push(head(&p, "Right now"));
    let v = match &st.st {
        None if !st.err.is_empty() => {
            c = c.push(srow(&p, G::Warn, "Couldn't check model storage", st.err.clone(), button(&p, "Try again", Kind::Normal, Some(Msg::Again))));
            return Some(c.into());
        }
        None => {
            c = c.push(note(&p, "Checking your bucket…", false));
            return Some(c.into());
        }
        Some(v) => v,
    };
    let set_up = v["setUp"] == true;
    let conn = v["connected"] == true;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    if conn {
        c = c.push(srow(&p, G::Check, format!("Connected to {}", s("bucket")), format!("{} · key {}", short_endpoint(&s("endpoint")), s("keyHint")), sec_chip(&p, "Connected", true)));
        let stored = &v["stored"];
        c = c.push(srow(&p, G::Drive, format!("{} stored · {} files", gb(stored["bytes"].as_f64().unwrap_or(0.0)), stored["objects"].as_u64().unwrap_or(0)), cost_words(v), Space::new().into()));
    } else if set_up {
        c = c.push(srow(&p, G::Warn, "Not connected", s("why"), button(&p, "Try again", Kind::Normal, (!st.busy).then_some(Msg::Again))));
    } else {
        c = c.push(srow(&p, G::Drive, "Not set up", s("why"), sec_chip(&p, "Off", false)));
    }

    c = c.push(head(&p, "Use my Cloudflare R2"));
    if set_up && !st.editing {
        c = c.push(srow(&p, G::Lock, "Endpoint, bucket and key", format!("{} · {}{}", short_endpoint(&s("endpoint")), s("bucket"), if s("keyHint").is_empty() { String::new() } else { format!(" · key {}", s("keyHint")) }), button(&p, "Change", Kind::Normal, Some(Msg::Edit))));
    } else {
        c = c.push(note(&p, "In Cloudflare: R2 › your bucket (private) › Settings › S3 API shows the endpoint. R2 › Manage API tokens › Create an Object Read & Write token for that bucket shows the Access Key ID and Secret once. They're kept in the system's password store, never in a file.", false));
        let w = Length::Fixed(sz(420.0));
        c = c.push(srow(&p, G::Globe, "Endpoint", "https://<account id>.r2.cloudflarestorage.com", field(&p, "https://…r2.cloudflarestorage.com", &st.endpoint, Msg::Endpoint).width(w).into()));
        c = c.push(srow(&p, G::Drive, "Bucket", "Private: public access off", field(&p, "hearth-models", &st.bucket, Msg::Bucket).width(w).into()));
        let keep = if set_up { " (leave empty to keep yours)" } else { "" };
        c = c.push(srow(&p, G::Lock, "Access Key ID", format!("From your R2 API token{keep}"), field(&p, "Access Key ID", &st.access, Msg::Access).width(w).into()));
        c = c.push(srow(&p, G::Lock, "Secret Access Key", format!("Shown once when you made the token{keep}"), field(&p, "Secret Access Key", &st.secret, Msg::Secret).secure(true).on_submit(Msg::Connect).width(w).into()));
        let ready = !st.busy && !st.endpoint.trim().is_empty();
        let mut r = row![button(&p, if st.busy { "Connecting…" } else { "Connect" }, Kind::Primary, ready.then_some(Msg::Connect))].spacing(10.0);
        if set_up {
            r = r.push(button(&p, "Cancel", Kind::Normal, Some(Msg::Cancel)));
        }
        c = c.push(r);
        if !ready && !st.busy {
            c = c.push(note(&p, "Put in your endpoint to connect", false));
        }
    }
    if set_up {
        c = c.push(srow(&p, G::Sync, "Test", "Checks your bucket can be reached with your key, right now", button(&p, "Test", Kind::Normal, (!st.busy).then_some(Msg::Test))));
        c = c.push(srow(&p, G::Close, "Remove", "Forgets the endpoint and your key on this PC. Your bucket and everything in it stay as they are", button(&p, "Remove", Kind::Danger, (!st.busy).then_some(Msg::Remove))));
    }

    c = c.push(head(&p, "Uploads"));
    let up = &v["upload"];
    let loc = &v["local"];
    if uploading(v) {
        let title = if up["waiting"] == true { "Waiting while you play…".to_string() } else { format!("Uploading… {} of {}", gb(up["done"].as_f64().unwrap_or(0.0)), gb(up["total"].as_f64().unwrap_or(0.0))) };
        let sub = format!("{} · {} of {} files · waits while a game runs; stopping keeps what was sent", up["current"].as_str().unwrap_or(""), up["sent"].as_u64().unwrap_or(0), up["files"].as_u64().unwrap_or(0));
        c = c.push(srow(&p, G::Update, title, sub, button(&p, "Stop", Kind::Normal, (!st.busy).then_some(Msg::Stop))));
        c = c.push(bar_of(&p, up["done"].as_f64().unwrap_or(0.0), up["total"].as_f64().unwrap_or(1.0).max(1.0)));
    } else if !conn {
        c = c.push(srow(&p, G::Update, "Upload what this PC has", "Connect your bucket first", button(&p, "Upload", Kind::Normal, None)));
    } else {
        let missing = loc["missing"].as_u64().unwrap_or(0);
        let mut sub = if missing > 0 {
            format!("{} model files ({}) aren't in your bucket yet. Afterwards about {} a month ({} from March 15, 2027)", missing, gb(loc["missingBytes"].as_f64().unwrap_or(0.0)), usd(&v["afterUpload"]["costMonth"]), usd(&v["afterUpload"]["costMonth2027"]))
        } else {
            "Everything on this PC is in your bucket ✓".to_string()
        };
        if let Some(n) = v["ollama"].as_u64().filter(|n| *n > 0) {
            sub.push_str(&format!(". Ollama's {n} models are got again from ollama.com to send them (Ollama keeps its own files where only it can read them)"));
        }
        if let Some(e) = up["error"].as_str().filter(|e| !e.is_empty()) {
            sub.push_str(&format!(" · Last time: {e}"));
        }
        c = c.push(srow(&p, G::Update, "Upload what this PC has", sub, button(&p, "Upload", Kind::Primary, (!st.busy).then_some(Msg::Upload))));
    }
    c = c.push(pictures_row(&p, v, conn, st.busy));
    let keep_on = v["keepUploading"] == true;
    c = c.push(srow(
        &p,
        G::Sync,
        "Keep uploading new ones",
        if conn { "Each model you get from now on is sent to your bucket after it's downloaded (in the background, waiting while you play)" } else { "Connect your bucket first" },
        switch(&p, keep_on, (conn && !st.busy).then_some(Msg::Keep(!keep_on))),
    ));
    if let Some(fb) = v["fallbacks"].as_array().filter(|f| !f.is_empty()) {
        let words: Vec<String> = fb.iter().map(|f| format!("{}: {}", f["key"].as_str().unwrap_or("").rsplit('/').next().unwrap_or(""), f["why"].as_str().unwrap_or(""))).collect();
        c = c.push(srow(&p, G::Info, "When your bucket couldn't help", words.join(" · "), Space::new().into()));
    }
    if !st.msg.is_empty() {
        c = c.push(srow(&p, if st.bad { G::Warn } else { G::Check }, st.msg.clone(), "", if st.bad { button(&p, "Try again", Kind::Normal, Some(Msg::Again)) } else { Space::new().into() }));
    }
    Some(c.into())
}

/// Your picture models (what you put in ComfyUI's models folders yourself, for Hearth Imagine and Hearth Forge): how
/// many are in your bucket, and Put them on this PC for the ones that aren't here.
pub fn pictures_row<'a>(p: &hearth_ui::Pal, v: &Value, conn: bool, busy: bool) -> Element<'a, Msg> {
    let pics = &v["pictures"];
    let rs = &v["restore"];
    let n = |k: &str| pics[k].as_u64().unwrap_or(0);
    let (sub, btn) = if !conn {
        ("Connect your bucket first".to_string(), None)
    } else if rs["running"] == true {
        (format!("Putting them on this PC… {} of {} · {}", gb(rs["done"].as_f64().unwrap_or(0.0)), gb(rs["total"].as_f64().unwrap_or(0.0)), rs["current"].as_str().unwrap_or("")), None)
    } else if n("notHere") > 0 {
        (format!("{} in your bucket ({}); {} aren't on this PC ({}). Each comes back checked against its own SHA-256", n("inBucket"), gb(pics["bytes"].as_f64().unwrap_or(0.0)), n("notHere"), gb(pics["notHereBytes"].as_f64().unwrap_or(0.0))), Some(Msg::Restore))
    } else {
        let mut w = format!("{} on this PC, {} in your bucket. What you put in ComfyUI's models folders (checkpoints, LoRAs, VAEs, upscalers, ControlNets…) goes up with Upload what this PC has", n("here"), n("inBucket"));
        if let Some(e) = rs["error"].as_str().filter(|e| !e.is_empty()) {
            w.push_str(&format!(" · Last time: {e}"));
        }
        (w, None)
    };
    let ready = btn.is_some() && !busy;
    srow(p, G::Picture, "Your picture models", sub, button(p, "Put them on this PC", Kind::Normal, if ready { btn } else { None }))
}

pub fn subscription(st: &State) -> Subscription<Msg> {
    if st.st.as_ref().is_some_and(|v| uploading(v) || v["restore"]["running"] == true) {
        return iced::time::every(std::time::Duration::from_secs(3)).map(|_| Msg::Tick);
    }
    Subscription::none()
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(st: &mut State) -> bool {
    if st.editing && st.st.as_ref().is_some_and(|v| v["setUp"] == true) {
        st.editing = false;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_cost_in_plain_words() {
        assert_eq!(gb(1.5e9), "1.5 GB");
        assert_eq!(gb(340e6), "340 MB");
        assert_eq!(gb(212.4e9), "212 GB");
        assert_eq!(short_endpoint("https://d1a0347b6b65a678762f776709121b4c.r2.cloudflarestorage.com"), "d1a034….r2.cloudflarestorage.com");
        let st = json!({"stored": {"costMonth": 1.5, "costMonth2027": 1.85}, "pricePerGbMonth": 0.015, "pricePerGbMonth2027": 0.0185, "freeGb": 10.0});
        let w = cost_words(&st);
        assert!(w.contains("About $1.50 a month"), "{w}");
        assert!(w.contains("$0.015 per GB after the first 10 GB"), "{w}");
        assert!(w.contains("March 15, 2027") && w.contains("$0.0185") && w.contains("$1.85"), "{w}");
    }

    #[test]
    fn reads_again_only_while_uploading() {
        let mut st = State::default();
        st.st = Some(json!({"upload": {"running": false}}));
        assert!(!uploading(st.st.as_ref().unwrap()));
        st.st = Some(json!({"upload": {"running": true}}));
        assert!(uploading(st.st.as_ref().unwrap()));
    }
}
