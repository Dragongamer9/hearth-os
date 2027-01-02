// Trivet's window (docs/TRIVET.md): Trivet's own page (ui/: the title bar, the spots' headers, the job bar, the team
// room, Jobs, Settings) with the three chats on top of it, each its own webview with its own web profile, put where
// the page says (the page measures its spots and sends their places). Trivet's script in each chat (ui/spot.js) finds
// the message box and the answers with the page readers (src/readers.json), types what Trivet sends, and tells Trivet
// what it saw through spot_report, the one call those pages may make.
//
//   hearth-trivet [--fullscreen] [--page spots|team|jobs|settings] [--job N]   the window (a second start hands its
//                                                                             page to the open one)
//   hearth-trivet --check | --show-box <ai> | --signin                       ask the open window (opens it if needed)
//   hearth-trivet --read-rules [CLAUDE.md]                                   the house rules from CLAUDE.md, saved
//   hearth-trivet --clear                                                    every sign-in and chat on this PC, cleared
//
// Locking: the state is one Mutex. Nothing that waits for the window's own thread (making a webview, asking a
// webview's address) is ever done while it's held: work is decided under the lock and done after (Act).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../hearth-apptheme/apptheme.rs"]
#[allow(dead_code)]
mod apptheme;

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::webview::{PageLoadEvent, WebviewBuilder};
use tauri::window::WindowBuilder;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl};
use trivet::jobs::{Book, Outgoing};
use trivet::protocol::{self, Block};
use trivet::{git, now_ms, rules, settings, sites};

const SPOT_JS: &str = include_str!("../ui/spot.js");
/// A chat that hasn't answered in this long is a problem the owner hears about.
const ANSWER_WAIT_MS: i64 = 20 * 60 * 1000;
/// Never two messages typed into the same chat closer than this (a person's pace).
const MIN_GAP_MS: i64 = 8000;

#[derive(Default, Clone, serde::Serialize)]
struct Typing {
    job: u64,
    id: String,
    text: String,
    at: i64,
    typed: bool,
    /// a new chat was opened for the job first; typing waits for its page
    nav: bool,
    from: String,
}

#[derive(Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Spot {
    id: String,
    /// live: true signed in, false signed out, None not known yet
    signed: Option<bool>,
    url: String,
    title: String,
    box_ok: Option<bool>,
    page_busy: bool,
    seen: i64,
    stepped: bool,
    pointing: bool,
    signing: bool,
    skipped: bool,
    popped: bool,
    made: bool,
    loading: bool,
    typing: Option<Typing>,
    last_typed: i64,
    lines: usize,
    checked: i64,
    check_ok: Option<bool>,
    check_why: String,
    limit: String,
    /// when its page last finished loading (Trivet's script there should speak within seconds)
    loaded_at: i64,
    /// when Sign in was pressed, and when its page started loading (a sign-in that sits says so: sites::signin_stuck)
    signing_at: i64,
    loading_at: i64,
}

#[derive(Clone, Copy, Default, Debug, serde::Deserialize, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    show: bool,
}

struct St {
    settings: Value,
    book: Book,
    spots: BTreeMap<String, Spot>,
    rects: BTreeMap<String, Rect>,
    expanded: Option<String>,
    show_setup: bool,
    owner: String,
    said: String,
    game_mode: bool,
    details: BTreeMap<u64, Value>,
    focus_ui: bool,
    page: String,
    last_sites_file: i64,
}

enum Act {
    Eval(String, String),
    Navigate(String, String),
    Bounds(String, Rect),
    Focus(String),
    Emit,
    Make(String),
    Popout(String),
    SaveCode(u64, String, Vec<Block>, String),
}

static ST: Mutex<Option<St>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

fn with<R>(f: impl FnOnce(&mut St) -> R) -> R {
    let mut g = ST.lock().unwrap_or_else(|p| p.into_inner());
    f(g.as_mut().expect("Trivet's state is made before the window"))
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029").replace("</", "<\\/")
}

fn label(id: &str) -> String {
    format!("spot-{id}")
}

fn name(id: &str) -> &'static str {
    sites::site(id).map(|s| s.name).unwrap_or("?")
}

/// The name jobs are "from": git's own name for you, else your login.
fn owner_name() -> String {
    let g = std::process::Command::new("git").args(["config", "--global", "user.name"]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if !g.is_empty() {
        return g;
    }
    std::env::var("USER").unwrap_or_else(|_| "you".into())
}

fn log(s: &str) {
    eprintln!("trivet: {s}");
    let p = trivet::data_dir().join("trivet.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {s}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

// ---------------------------------------------------------------- what the page is shown

fn spot_view(s: &St, id: &str, idx: usize) -> Value {
    let sp = s.spots.get(id).cloned().unwrap_or_default();
    let site = sites::site(id).expect("one of the three");
    let job = s.book.jobs.iter().rev().find(|j| j.live());
    let role_long = ["Lead: plans and reviews", "Writes the code", "Writes the tests"][idx.min(2)];
    let role_short = ["Lead", "Code", "Tests"][idx.min(2)];
    let crew = ["lead: plans, reviews", "writes the code", "writes the tests"][idx.min(2)];
    // its page loaded but Trivet's script there hasn't said a word: say so (never a spinner that doesn't stop)
    let deaf = sp.made && !sp.loading && sites::page_is(id, &sp.url) && sp.loaded_at > 0 && sp.seen < sp.loaded_at && now_ms() - sp.loaded_at > 15_000;
    let (light, status, short) = if deaf {
        ("off", "Can't read its page".to_string(), "Can't read".to_string())
    } else if !sp.made || (sp.loading && sp.signed.is_none()) {
        ("off", "Opening…".to_string(), "Opening".to_string())
    } else if sp.signed == Some(false) {
        if sp.signing { ("busy", "On its sign-in page".into(), "Signing in".into()) } else if sp.skipped { ("off", "Skipped for now".into(), "Skipped".into()) } else { ("off", "Not set up".into(), "Not set up".into()) }
    } else if sp.pointing {
        ("busy", "Show me the box".into(), "Pointing".into())
    } else if sp.stepped {
        ("off", "You have it".into(), "You".into())
    } else if let Some(t) = sp.typing.as_ref().filter(|t| !t.typed) {
        let _ = t;
        ("busy", "Typing…".into(), "Typing".into())
    } else if let Some(b) = job.and_then(|j| j.busy.get(id)) {
        let d = protocol::doing(&b.task);
        let sh = job.and_then(|j| j.steps.iter().find(|st| st.who == id && st.state == "now")).map(|st| st.name.clone()).unwrap_or_else(|| "Busy".into());
        ("busy", d, sh)
    } else if let Some(n) = job.and_then(|j| j.next.iter().find(|n| n.to == id)) {
        let w = n.task.split_whitespace().next().unwrap_or("answer").to_lowercase();
        ("wait", format!("Waiting to {w}"), "Waiting".into())
    } else if job.map(|j| j.lead == id && !j.busy.is_empty() && j.state == "running").unwrap_or(false) {
        // the lead, while the others work: it reviews what comes back
        ("wait", "Waiting to review".into(), "Waiting".into())
    } else if let Some(h) = job.and_then(|j| j.events.iter().rev().find(|e| e.kind == "handoff" && e.from == id)) {
        let after = job.map(|j| j.events.iter().rev().take_while(|e| !(e.kind == "handoff" && e.from == id)).all(|e| e.from != id)).unwrap_or(true);
        if after { ("idle", format!("Done · handed to {}", name(&h.to)), "Done".into()) } else { ("idle", "Ready".into(), "Ready".into()) }
    } else if sp.signed == Some(true) {
        ("idle", "Ready".into(), "Ready".into())
    } else {
        ("off", "Opening…".into(), "Opening".into())
    };
    let crew_status = if sp.stepped { "You're in its chat".to_string() } else if light == "busy" && sp.signed == Some(true) { "Busy".into() } else if light == "wait" { "Waiting".into() } else if sp.signed == Some(false) { "Not signed in".into() } else { "Ready".into() };
    let rect = s.rects.get(id).copied().unwrap_or_default();
    json!({
        "id": id, "name": site.name, "host": site.host, "mark": site.mark, "role": role_long, "roleShort": role_short, "crew": crew,
        "signed": sp.signed, "signing": sp.signing, "skipped": sp.skipped, "stepped": sp.stepped, "pointing": sp.pointing,
        "popped": sp.popped, "made": sp.made, "loading": sp.loading, "boxOk": sp.box_ok, "limit": sp.limit,
        "light": light, "status": status, "short": short, "crewStatus": crew_status, "lines": sp.lines,
        "checked": sp.checked, "checkOk": sp.check_ok, "checkWhy": sp.check_why, "url": sp.url, "visible": rect.show,
        "deaf": deaf,
        "stuck": sites::signin_stuck(sp.signing, sp.signed, sp.signing_at, sp.loading, sp.loading_at, now_ms()),
        "typing": sp.typing.as_ref().map(|t| t.typed).unwrap_or(false), "reading": sp.typing.as_ref().map(|t| t.typed).unwrap_or(false),
    })
}

fn job_view(j: &trivet::jobs::Job, now: i64) -> Value {
    let mut v = serde_json::to_value(j).unwrap_or(Value::Null);
    if let Some(o) = v.as_object_mut() {
        o.insert("stepNow".into(), json!(j.step_now()));
        o.insert("startedText".into(), json!(trivet::clock(j.started)));
        o.insert("finishedText".into(), json!(if j.finished > 0 { trivet::clock(j.finished) } else { String::new() }));
        let bar = j.busy.iter().next().map(|(who, b)| {
            let d = protocol::doing(&b.task);
            let mut c = d.chars();
            let low = match c.next() { Some(f) => f.to_lowercase().collect::<String>() + c.as_str(), None => String::new() };
            json!({"who": who, "text": format!("{} is {}", name(who), low.trim_start_matches("working: ")), "min": ((now - b.since) / 60000).max(0), "short": format!("{}: {}", name(who), j.steps.iter().find(|s| s.who == *who && s.state == "now").map(|s| s.name.to_lowercase()).unwrap_or_else(|| "busy".into()))})
        });
        o.insert("bar".into(), bar.unwrap_or(Value::Null));
        if let Some(b) = o.get_mut("busy").and_then(|b| b.as_object_mut()) {
            for (_, x) in b.iter_mut() {
                let d = protocol::doing(x["task"].as_str().unwrap_or(""));
                x["doing"] = json!(d);
            }
        }
        if let Some(n) = j.next.first() {
            o.insert("nextIn".into(), json!(((n.due - now) / 1000).max(0)));
        }
        // the feed's times as the page shows them
        if let Some(ev) = o.get_mut("events").and_then(|e| e.as_array_mut()) {
            for e in ev.iter_mut() {
                let at = e["at"].as_i64().unwrap_or(0);
                e["time"] = json!(if now - at < 60_000 { "now".to_string() } else { trivet::clock(at).trim_end_matches(" am").trim_end_matches(" pm").to_string() });
                e["clock"] = json!(trivet::clock(at));
                if let Some(f) = e.get_mut("full") {
                    if f.as_str().map(|s| s.len() > 600).unwrap_or(false) {
                        *f = json!(true); // asked for whole with job.answer
                    }
                }
            }
        }
        o.remove("last");
    }
    v
}

fn state_json(s: &St) -> Value {
    let now = now_ms();
    let order: Vec<String> = s.settings["spots"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let spots: Vec<Value> = order.iter().enumerate().map(|(i, id)| spot_view(s, id, i)).collect();
    let current = s.book.jobs.iter().rev().find(|j| j.live()).map(|j| job_view(j, now));
    let jobs: Vec<Value> = s.book.jobs.iter().rev().take(60).map(|j| json!({
        "id": j.id, "title": j.title, "state": j.state, "started": trivet::day_clock(j.started), "finished": if j.finished > 0 { trivet::clock(j.finished) } else { String::new() },
        "ais": j.ais, "handOffs": j.hand_offs, "summary": j.summary, "branch": j.branch.as_ref().map(|b| b.branch.clone()),
    })).collect();
    let signed = s.spots.values().filter(|p| p.signed == Some(true)).count();
    json!({
        "settings": s.settings, "owner": s.owner, "spots": spots, "order": order, "job": current, "jobs": jobs, "ready": s.book.ready(),
        "setup": s.show_setup || (s.settings["setupDone"] != true && signed < 3), "signedCount": signed, "expanded": s.expanded,
        "said": s.said, "gameMode": s.game_mode, "readersSerial": sites::readers_serial(),
        "rulesUpdated": s.settings["rulesUpdated"].as_i64().filter(|t| *t > 0).map(trivet::day_clock).unwrap_or_default(),
        "repo": git::info(s.settings["repo"].as_str().unwrap_or("")), "page": s.page, "now": now,
        "textScale": text_scale(), "reduceMotion": reduce_motion(),
    })
}

fn emit_state() {
    let v = with(|s| state_json(s));
    if let Some(app) = APP.get() {
        let _ = app.emit_to("ui", "trivet://state", v);
    }
}

// ---------------------------------------------------------------- doing what was decided

fn run(acts: Vec<Act>) {
    let Some(app) = APP.get() else { return };
    let mut emit = false;
    for a in acts {
        match a {
            Act::Eval(l, js) => {
                if let Some(w) = app.get_webview(&l) {
                    let _ = w.eval(js.as_str());
                }
            }
            Act::Navigate(l, url) => {
                if let (Some(w), Ok(u)) = (app.get_webview(&l), url.parse::<tauri::Url>()) {
                    let _ = w.navigate(u);
                }
            }
            Act::Bounds(l, r) => place(app, &l, r),
            Act::Focus(l) => {
                if let Some(w) = app.get_webview(&l) {
                    let _ = w.set_focus();
                }
            }
            Act::Emit => emit = true,
            Act::Make(id) => make_spot(app, &id),
            Act::Popout(id) => popout(app, &id),
            Act::SaveCode(job, from, blocks, msg) => save_code(job, from, blocks, msg),
        }
    }
    if emit {
        emit_state();
    }
}

fn place(app: &AppHandle, l: &str, r: Rect) {
    let Some(w) = app.get_webview(l) else { return };
    if r.show && r.w >= 40.0 && r.h >= 40.0 {
        let _ = w.set_position(LogicalPosition::new(r.x, r.y));
        let _ = w.set_size(LogicalSize::new(r.w, r.h));
        let _ = w.show();
    } else {
        let _ = w.hide();
    }
}

fn spot_script(id: &str, readers: &Value) -> String {
    let conf = json!({"spot": id, "name": name(id), "host": sites::site(id).map(|x| x.host).unwrap_or(""), "readers": readers["sites"][id], "fixture": std::env::var_os("HEARTH_TRIVET_SITES").is_some()});
    format!("window.__TRIVET_CONF = {};\n{}", conf, SPOT_JS)
}

/// A spot's webview, on its own web profile, inside the main window (hidden until the page places it).
fn make_spot(app: &AppHandle, id: &str) {
    if app.get_webview(&label(id)).is_some() {
        return;
    }
    let Some(win) = app.get_window("main") else { return };
    let readers = with(|s| sites::readers(&s.settings["readers"]));
    let url = sites::address(id, false);
    let Ok(u) = url.parse() else { return };
    let prof = sites::profile(id);
    let _ = std::fs::create_dir_all(&prof);
    let sid = id.to_string();
    let mut b = WebviewBuilder::new(label(id), WebviewUrl::External(u)).data_directory(prof);
    if let Some(ua) = sites::agent(id) {
        b = b.user_agent(ua);
    }
    let b = b
        .initialization_script(&spot_script(id, &readers))
        .on_page_load(move |_w, p| {
            let started = matches!(p.event(), PageLoadEvent::Started);
            let url = p.url().to_string();
            let sid = sid.clone();
            std::thread::spawn(move || {
                let acts = with(|s| {
                    let mut acts = vec![Act::Emit];
                    if !started {
                        // the page readers as they are now (Show me the box may have changed them since it opened)
                        let rd = sites::readers(&s.settings["readers"]);
                        acts.push(Act::Eval(label(&sid), format!("window.__trivet && window.__trivet.setReaders({})", rd["sites"][sid.as_str()])));
                    }
                    if let Some(sp) = s.spots.get_mut(&sid) {
                        sp.loading = started;
                        if started {
                            sp.loading_at = now_ms();
                        }
                        sp.url = url;
                        if !started {
                            sp.loaded_at = now_ms();
                        }
                        if !started {
                            // a page that loaded while Trivet waited to type into a new chat: type now
                            if let Some(t) = sp.typing.as_mut().filter(|t| t.nav && !t.typed) {
                                t.nav = false;
                                t.at = now_ms();
                                acts.push(Act::Eval(label(&sid), type_js(t)));
                            }
                        }
                    }
                    acts
                });
                run(acts);
            });
        });
    match win.add_child(b, LogicalPosition::new(0.0, 0.0), LogicalSize::new(10.0, 10.0)) {
        Ok(w) => {
            let _ = w.hide();
            let r = with(|s| {
                if let Some(sp) = s.spots.get_mut(id) {
                    sp.made = true;
                    sp.loading = true;
                    sp.loading_at = now_ms();
                }
                s.rects.get(id).copied()
            });
            if let Some(r) = r {
                place(app, &label(id), r);
            }
            log(&format!("{id}: opened {url}"));
        }
        Err(e) => {
            log(&format!("{id}: couldn't open its page: {e}"));
            with(|s| s.said = format!("Couldn't open {}'s page: {e}", name(id)));
        }
    }
    emit_state();
}

fn type_js(t: &Typing) -> String {
    let tag = format!("Typed by Trivet · {}", trivet::clock(t.at));
    format!("window.__trivet && window.__trivet.type({}, {}, {})", js_str(&t.id), js_str(&t.text), js_str(&tag))
}

/// Pop out: the spot's chat in a window of its own (where it was last, with Remember where); closing it puts the chat
/// back in its spot.
fn popout(app: &AppHandle, id: &str) {
    let lbl = format!("pop-{id}");
    if let Some(w) = app.get_window(&lbl) {
        let _ = w.set_focus();
        return;
    }
    let (place_at, remember) = with(|s| (s.settings["popPlaces"][id].clone(), s.settings["popOut"] != "beside"));
    let mut b = WindowBuilder::new(app, &lbl).title(format!("{} · Trivet", name(id))).inner_size(900.0, 760.0).min_inner_size(420.0, 360.0);
    if remember {
        if let (Some(x), Some(y), Some(w), Some(h)) = (place_at["x"].as_f64(), place_at["y"].as_f64(), place_at["w"].as_f64(), place_at["h"].as_f64()) {
            b = b.position(x, y).inner_size(w.max(420.0), h.max(360.0));
        }
    }
    let win = match b.build() {
        Ok(w) => w,
        Err(e) => {
            with(|s| s.said = format!("Couldn't pop out {}: {e}", name(id)));
            emit_state();
            return;
        }
    };
    fit_to_screen(&win);
    let Some(wv) = app.get_webview(&label(id)) else { return };
    if let Err(e) = wv.reparent(&win) {
        let _ = win.destroy();
        with(|s| s.said = format!("Couldn't pop out {}: {e}", name(id)));
        emit_state();
        return;
    }
    let sz = win.inner_size().ok().map(|p| p.to_logical::<f64>(win.scale_factor().unwrap_or(1.0))).unwrap_or(LogicalSize::new(900.0, 760.0));
    let _ = wv.set_position(LogicalPosition::new(0.0, 0.0));
    let _ = wv.set_size(sz);
    let _ = wv.show();
    with(|s| if let Some(sp) = s.spots.get_mut(id) { sp.popped = true });
    let sid = id.to_string();
    let w2 = win.clone();
    win.on_window_event(move |e| match e {
        tauri::WindowEvent::Resized(p) => {
            let l = p.to_logical::<f64>(w2.scale_factor().unwrap_or(1.0));
            if let Some(app) = APP.get() {
                if let Some(wv) = app.get_webview(&label(&sid)) {
                    let _ = wv.set_size(l);
                }
            }
        }
        tauri::WindowEvent::CloseRequested { .. } => {
            let sc = w2.scale_factor().unwrap_or(1.0);
            let pos = w2.outer_position().ok().map(|p| p.to_logical::<f64>(sc));
            let size = w2.inner_size().ok().map(|p| p.to_logical::<f64>(sc));
            let sid = sid.clone();
            if let Some(app) = APP.get() {
                if let (Some(wv), Some(main)) = (app.get_webview(&label(&sid)), app.get_window("main")) {
                    let _ = wv.reparent(&main);
                }
            }
            std::thread::spawn(move || {
                if let (Some(p), Some(z)) = (pos, size) {
                    let mut places = with(|s| s.settings["popPlaces"].clone());
                    if !places.is_object() {
                        places = json!({});
                    }
                    places[&sid] = json!({"x": p.x, "y": p.y, "w": z.width, "h": z.height});
                    let mut m = Map::new();
                    m.insert("popPlaces".into(), places);
                    if let Ok(v) = settings::set(&m) {
                        with(|s| s.settings = v);
                    }
                }
                let r = with(|s| {
                    if let Some(sp) = s.spots.get_mut(&sid) {
                        sp.popped = false;
                    }
                    s.rects.get(&sid).copied().unwrap_or_default()
                });
                run(vec![Act::Bounds(label(&sid), r), Act::Emit]);
            });
        }
        _ => {}
    });
    emit_state();
}

/// Nothing opens bigger than the screen (red flag 16): the window fits inside the screen it's on, at any scale.
fn fit_to_screen(w: &tauri::Window) {
    let Ok(Some(m)) = w.current_monitor() else { return };
    let sc = m.scale_factor();
    let screen = m.size().to_logical::<f64>(sc);
    let Ok(sz) = w.inner_size() else { return };
    let cur = sz.to_logical::<f64>(sc);
    let nw = cur.width.min(screen.width * 0.96);
    let nh = cur.height.min(screen.height * 0.92);
    if nw < cur.width || nh < cur.height {
        let _ = w.set_size(LogicalSize::new(nw, nh));
    }
}

// ---------------------------------------------------------------- what the chats' pages report

#[tauri::command]
async fn spot_report(webview: tauri::Webview, msg: Value) {
    let lbl = webview.label().to_string();
    let Some(id) = lbl.strip_prefix("spot-").map(str::to_string) else { return };
    if sites::site(&id).is_none() {
        return;
    }
    let url = webview.url().map(|u| u.to_string()).unwrap_or_default();
    if !sites::page_is(&id, &url) && msg["kind"] != "pad" {
        return; // a sign-in page on another site, or anything else: not listened to
    }
    let acts = with(|s| report(s, &id, &url, &msg));
    run(acts);
}

fn report(s: &mut St, id: &str, url: &str, m: &Value) -> Vec<Act> {
    let now = now_ms();
    let kind = m["kind"].as_str().unwrap_or("");
    let mut acts = vec![];
    let job_id = s.book.jobs.iter().rev().find(|j| j.live()).map(|j| j.id);
    match kind {
        "status" => {
            let sp = s.spots.entry(id.to_string()).or_default();
            let signed = m["signedIn"].as_bool();
            let changed = sp.signed != signed || sp.box_ok != m["box"].as_bool() || sp.page_busy != (m["busy"] == true) || sp.url != url;
            sp.signed = signed;
            sp.box_ok = m["box"].as_bool();
            sp.page_busy = m["busy"] == true;
            sp.url = url.to_string();
            sp.title = m["title"].as_str().unwrap_or("").chars().take(120).collect();
            sp.seen = now;
            sp.loading = false;
            if signed == Some(true) {
                sp.signing = false;
            }
            if changed {
                acts.push(Act::Emit);
                write_sites_file(s, true);
            }
        }
        "typed" => {
            let ok = m["ok"] == true;
            let tid = m["id"].as_str().unwrap_or("").to_string();
            let t = s.spots.get(id).and_then(|sp| sp.typing.clone()).filter(|t| t.id == tid);
            if let Some(t) = t {
                if ok {
                    if let Some(sp) = s.spots.get_mut(id) {
                        if let Some(tt) = sp.typing.as_mut() {
                            tt.typed = true;
                        }
                        sp.last_typed = now;
                    }
                    if let Some(j) = s.book.get(t.job) {
                        j.chats.insert(id.to_string(), url.to_string());
                    }
                } else {
                    let kind = m["what"].as_str().unwrap_or("box");
                    let why = match kind {
                        "box" => format!("Trivet can't find {}'s message box, so the hand-off to it is waiting. Your message is saved.", name(id)),
                        "send" => format!("Trivet typed into {}'s box but couldn't send it. Your message is saved.", name(id)),
                        "signed-out" => format!("{} is signed out, so the hand-off to it is waiting. Sign in, then Try again.", name(id)),
                        _ => format!("{} couldn't take the message: {}", name(id), m["why"].as_str().unwrap_or("")),
                    };
                    if let Some(sp) = s.spots.get_mut(id) {
                        sp.typing = None;
                    }
                    if let Some(j) = s.book.get(t.job) {
                        j.could_not_type(&Outgoing { to: id.to_string(), text: t.text.clone() }, kind, &why, now);
                    }
                    let _ = s.book.save();
                    log(&format!("{id}: couldn't type ({kind})"));
                }
                acts.push(Act::Emit);
            }
        }
        "reading" => {
            if let Some(sp) = s.spots.get_mut(id) {
                sp.lines = m["lines"].as_u64().unwrap_or(0) as usize;
            }
            if let Some(j) = job_id.and_then(|i| s.book.get(i)) {
                if let Some(b) = j.busy.get_mut(id) {
                    b.lines = m["lines"].as_u64().unwrap_or(0) as usize;
                }
            }
            acts.push(Act::Emit);
        }
        "answer" => {
            let tid = m["id"].as_str().unwrap_or("").to_string();
            let t = s.spots.get(id).and_then(|sp| sp.typing.clone()).filter(|t| t.id == tid);
            let Some(t) = t else { return acts };
            let text = m["text"].as_str().unwrap_or("").to_string();
            let blocks: Vec<Block> = serde_json::from_value(m["blocks"].clone()).unwrap_or_default();
            if let Some(sp) = s.spots.get_mut(id) {
                sp.typing = None;
                sp.lines = 0;
            }
            let st = s.settings.clone();
            let mut save = None;
            if let Some(j) = s.book.get(t.job) {
                j.chats.insert(id.to_string(), url.to_string());
                j.answered(id, &text, &blocks, &st, now);
                if let Some(e) = j.events.iter_mut().rev().find(|e| e.kind == "answer" && e.from == id) {
                    e.mid = m["mid"].as_i64().unwrap_or(e.mid);
                }
                let files: Vec<Block> = blocks.iter().filter(|b| git::safe_path(&b.file).is_some()).cloned().collect();
                if j.branch.is_some() && !files.is_empty() {
                    let sum = j.events.iter().rev().find(|e| e.kind == "answer").map(|e| e.text.clone()).unwrap_or_default();
                    save = Some(Act::SaveCode(j.id, id.to_string(), files, format!("Job {}: {}'s part: {}", j.id, name(id), protocol::short(&sum, 60))));
                }
            }
            let _ = s.book.save();
            log(&format!("{id}: answer read ({} lines, {} code blocks)", text.lines().count(), blocks.len()));
            if s.book.get(t.job).map(|j| j.state == "done").unwrap_or(false) {
                log(&format!("job {}: done", t.job));
            }
            acts.extend(save);
            acts.push(Act::Emit);
        }
        "fail" => {
            // reading the answer stopped working
            let tid = m["id"].as_str().unwrap_or("").to_string();
            if let Some(t) = s.spots.get(id).and_then(|sp| sp.typing.clone()).filter(|t| t.id == tid) {
                if let Some(sp) = s.spots.get_mut(id) {
                    sp.typing = None;
                }
                let what = format!("Trivet can't read {}'s answer off its page (the page has changed). The job is paused; nothing typed is lost.", name(id));
                if let Some(j) = s.book.get(t.job) {
                    j.trouble(id, "read", &what, now);
                }
                let _ = s.book.save();
                acts.push(Act::Emit);
            }
        }
        "limit" => {
            let text = m["text"].as_str().unwrap_or("").chars().take(200).collect::<String>();
            if let Some(sp) = s.spots.get_mut(id) {
                sp.limit = text.clone();
                sp.typing = None;
            }
            let what = format!("{} has hit its plan's limit (“{}”). Hand the job to another AI, or try again later.", name(id), protocol::short(&text, 80));
            if let Some(j) = job_id.and_then(|i| s.book.get(i)) {
                j.trouble(id, "limit", &what, now);
            }
            let _ = s.book.save();
            acts.push(Act::Emit);
        }
        "stepin" => {
            if s.settings["waitWhileTyping"] != false {
                if let Some(sp) = s.spots.get_mut(id) {
                    if !sp.stepped {
                        sp.stepped = true;
                        acts.push(Act::Emit);
                    }
                }
            }
        }
        "pointed" => {
            let sel = m["selector"].as_str().unwrap_or("").to_string();
            if let Some(sp) = s.spots.get_mut(id) {
                sp.pointing = false;
            }
            if !sel.is_empty() && sel.len() < 400 {
                let mut r = s.settings["readers"].clone();
                if !r.is_object() {
                    r = json!({});
                }
                r[id] = json!({"box": sel, "at": now});
                let mut ch = Map::new();
                ch.insert("readers".into(), r);
                match settings::set(&ch) {
                    Ok(v) => {
                        s.settings = v;
                        let rd = sites::readers(&s.settings["readers"]);
                        acts.push(Act::Eval(label(id), format!("window.__trivet && window.__trivet.setReaders({})", rd["sites"][id])));
                        s.said = format!("Trivet will use that box for {} from now on.", name(id));
                        for j in s.book.jobs.iter_mut().filter(|j| j.problem.as_ref().map(|p| p.spot == id).unwrap_or(false)) {
                            j.retry(now);
                        }
                    }
                    Err(e) => s.said = e,
                }
            }
            acts.push(Act::Emit);
        }
        "check" => {
            if let Some(sp) = s.spots.get_mut(id) {
                sp.checked = now;
                let signed = m["signedIn"].as_bool();
                let (ok, why) = if signed == Some(false) {
                    (None, "signed out: sign in to check".to_string())
                } else if m["box"] != true {
                    (Some(false), "can't find the message box".to_string())
                } else {
                    (Some(true), "works".to_string())
                };
                sp.check_ok = ok;
                sp.check_why = why;
            }
            write_sites_file(s, true);
            acts.push(Act::Emit);
        }
        "pad" => {
            // a press on the controller while a chat had the focus: Trivet's page handles it
            let b = m["b"].as_i64().unwrap_or(-1);
            if b == 1 {
                acts.push(Act::Focus("ui".into()));
            }
            if let Some(app) = APP.get() {
                let _ = app.emit_to("ui", "trivet://pad", json!({"b": b, "spot": id}));
            }
        }
        _ => {}
    }
    acts
}

/// What Settings › Hearth › Trivet (both Settings apps) shows about the sites, as Trivet last saw them
/// (~/.local/state/hearth-trivet/sites.json, with its time: red flag 18).
fn write_sites_file(s: &mut St, force: bool) {
    let now = now_ms();
    if !force && now - s.last_sites_file < 60_000 {
        return;
    }
    s.last_sites_file = now;
    let mut m = Map::new();
    for (id, sp) in &s.spots {
        m.insert(id.clone(), json!({"signedIn": sp.signed, "box": sp.box_ok, "checked": sp.checked, "ok": sp.check_ok, "why": sp.check_why}));
    }
    let st = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| trivet::home().join(".local/state"));
    let p = st.join("hearth-trivet/sites.json");
    let problem = s.book.jobs.iter().rev().find_map(|j| j.problem.clone()).map(|p| json!({"spot": p.spot, "kind": p.kind, "what": p.what, "message": p.message}));
    let _ = trivet::appfile::write_json(&p, &json!({"at": now, "sites": m, "readersSerial": sites::readers_serial(), "problem": problem}));
}

// ---------------------------------------------------------------- the heartbeat: hand-offs at a person's pace

fn tick() -> Vec<Act> {
    with(|s| {
        let now = now_ms();
        let mut acts = vec![];
        let rules: Vec<String> = s.settings["rules"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let wait_typing = s.settings["waitWhileTyping"] != false;
        let new_chat = s.settings["newChatPerJob"] != false;
        // an answer that never came
        let mut late = vec![];
        for (id, sp) in s.spots.iter() {
            if let Some(t) = &sp.typing {
                if now - t.at > ANSWER_WAIT_MS {
                    late.push((id.clone(), t.job));
                }
            }
        }
        for (id, job) in late {
            if let Some(sp) = s.spots.get_mut(&id) {
                sp.typing = None;
            }
            if let Some(j) = s.book.get(job) {
                j.trouble(&id, "read", &format!("{} hasn't answered in 20 minutes. Look at its chat, then Try again.", name(&id)), now);
            }
            let _ = s.book.save();
            acts.push(Act::Emit);
        }
        let Some(job) = s.book.jobs.iter().rev().find(|j| j.live()).map(|j| j.id) else { return acts };
        let due = s.book.get(job).and_then(|j| j.due(now).cloned());
        if let Some(n) = due {
            let sp = s.spots.get(&n.to).cloned().unwrap_or_default();
            let ready = sp.made && sp.typing.is_none() && !sp.pointing && !(wait_typing && sp.stepped) && now - sp.last_typed >= MIN_GAP_MS && !sp.page_busy;
            if sp.signed == Some(false) && !sp.signing {
                let out = Outgoing { to: n.to.clone(), text: String::new() };
                if let Some(j) = s.book.get(job) {
                    if let Some(o) = j.take_next(&rules, now) {
                        j.could_not_type(&o, "signed-out", &format!("{} isn't signed in, so the hand-off to it is waiting. Sign in, or hand it to another AI.", name(&out.to)), now);
                    }
                }
                let _ = s.book.save();
                acts.push(Act::Emit);
            } else if ready && sp.signed == Some(true) {
                let fresh = new_chat && s.book.get(job).map(|j| !j.chats.contains_key(&n.to)).unwrap_or(false);
                if let Some(o) = s.book.get(job).and_then(|j| j.take_next(&rules, now)) {
                    let from = n.from.clone();
                    let t = Typing { job, id: format!("{job}-{}", now), text: o.text.clone(), at: now, typed: false, nav: fresh, from: from.clone() };
                    // the answer it was handed from gets its "handed to" tag
                    if sites::site(&from).is_some() {
                        acts.push(Act::Eval(label(&from), format!("window.__trivet && window.__trivet.mark(null, {})", js_str(&format!("Read by Trivet · handed to {}", name(&o.to))))));
                    }
                    if fresh {
                        acts.push(Act::Navigate(label(&o.to), sites::address(&o.to, true)));
                    } else {
                        acts.push(Act::Eval(label(&o.to), type_js(&t)));
                    }
                    if let Some(sp) = s.spots.get_mut(&o.to) {
                        sp.typing = Some(t);
                    }
                    let _ = s.book.save();
                    log(&format!("job {job}: typing to {}", o.to));
                    acts.push(Act::Emit);
                }
            }
        }
        // a countdown is showing: keep the page's numbers moving
        if s.book.get(job).map(|j| !j.next.is_empty() || !j.busy.is_empty()).unwrap_or(false) {
            acts.push(Act::Emit);
        }
        write_sites_file(s, false);
        acts
    })
}

fn save_code(job: u64, from: String, blocks: Vec<Block>, msg: String) {
    std::thread::spawn(move || {
        let br = with(|s| s.book.get(job).and_then(|j| j.branch.clone()));
        let Some(mut b) = br else { return };
        let r = git::save(&mut b, &blocks, &msg);
        let mut text = String::new();
        let mut ok = false;
        match r {
            Ok(Some((sha, files))) => {
                let pushed = git::push(&mut b);
                ok = true;
                text = match pushed {
                    Ok(()) => format!("Saved {} file{} to {} as {} ({sha}); sent to GitHub for CI", files.len(), if files.len() == 1 { "" } else { "s" }, b.branch, b.who),
                    Err(e) => format!("Saved {} file{} to {} as {} ({sha}) on this PC. {e}", files.len(), if files.len() == 1 { "" } else { "s" }, b.branch, b.who),
                };
            }
            Ok(None) => {}
            Err(e) => text = format!("Couldn't save {}'s code: {e}", name(&from)),
        }
        if text.is_empty() {
            return;
        }
        let tag = format!("Saved to {} by Trivet", b.branch);
        with(|s| {
            if let Some(j) = s.book.get(job) {
                j.branch = Some(b.clone());
                j.events.push(trivet::jobs::Event { kind: if ok { "saved".into() } else { "problem".into() }, at: now_ms(), from: from.clone(), text, ..Default::default() });
            }
            let _ = s.book.save();
        });
        let mut acts = vec![Act::Emit];
        if ok {
            acts.push(Act::Eval(label(&from), format!("window.__trivet && window.__trivet.mark(null, {}, 'branch')", js_str(&tag))));
        }
        run(acts);
    });
}

// ---------------------------------------------------------------- what Trivet's own page asks for

#[tauri::command]
async fn call(app: AppHandle, method: String, args: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || handle(&app, &method, &args)).await.map_err(|e| e.to_string())?
}

fn arg<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("")
}

fn handle(app: &AppHandle, method: &str, a: &Value) -> Result<Value, String> {
    let now = now_ms();
    match method {
        "state" => Ok(with(|s| state_json(s))),
        "layout" => {
            let rects: BTreeMap<String, Rect> = serde_json::from_value(a["rects"].clone()).unwrap_or_default();
            let acts = with(|s| {
                let mut acts = vec![];
                for (id, r) in rects {
                    if sites::site(&id).is_none() {
                        continue;
                    }
                    let popped = s.spots.get(&id).map(|p| p.popped).unwrap_or(false);
                    if s.rects.get(&id) != Some(&r) || !popped {
                        s.rects.insert(id.clone(), r);
                        if !popped {
                            acts.push(Act::Bounds(label(&id), r));
                        }
                    }
                }
                if let Some(p) = a["page"].as_str() {
                    s.page = p.to_string();
                }
                acts
            });
            run(acts);
            Ok(Value::Null)
        }
        "win" => {
            let Some(w) = app.get_window("main") else { return Ok(Value::Null) };
            match arg(a, "op") {
                "min" => { let _ = w.minimize(); }
                "max" => { if w.is_maximized().unwrap_or(false) { let _ = w.unmaximize(); } else { let _ = w.maximize(); } }
                "close" => { let _ = w.close(); }
                "drag" => { let _ = w.start_dragging(); }
                "resize" => {
                    use tauri_runtime::ResizeDirection as D;
                    let d = match arg(a, "dir") { "n" => D::North, "s" => D::South, "e" => D::East, "w" => D::West, "ne" => D::NorthEast, "nw" => D::NorthWest, "se" => D::SouthEast, _ => D::SouthWest };
                    let _ = w.start_resize_dragging(d);
                }
                _ => {}
            }
            Ok(Value::Null)
        }
        "set" => {
            let ch = a["changes"].as_object().cloned().unwrap_or_default();
            let v = settings::set(&ch)?;
            let order_changed = ch.contains_key("spots") || ch.contains_key("layout");
            with(|s| s.settings = v);
            let _ = order_changed;
            emit_state();
            Ok(Value::Null)
        }
        "spot" => spot_op(app, arg(a, "id"), arg(a, "op"), a),
        "job.start" => {
            let text = arg(a, "text").trim().to_string();
            if text.is_empty() {
                return Err("Say what the job is first".into());
            }
            let lead = a["to"].as_str().filter(|t| sites::site(t).is_some()).map(String::from).unwrap_or_else(|| with(|s| s.settings["spots"][0].as_str().unwrap_or("claude").to_string()));
            let repo = with(|s| s.settings["repo"].as_str().unwrap_or("").to_string());
            let save_code = a["saveCode"] != false && !repo.is_empty();
            let (id, title) = with(|s| {
                if let Some(j) = s.book.current() {
                    j.stop(now);
                }
                let owner = s.owner.clone();
                let order: Vec<String> = s.settings["spots"].as_array().map(|x| x.iter().filter_map(|y| y.as_str().map(String::from)).collect()).unwrap_or_default();
                let team: Vec<&str> = order.iter().filter(|i| s.spots.get(*i).map(|p| p.signed == Some(true)).unwrap_or(false) || **i == lead).map(|i| name(i)).collect();
                let rules: Vec<String> = s.settings["rules"].as_array().map(|x| x.iter().filter_map(|y| y.as_str().map(String::from)).collect()).unwrap_or_default();
                let j = s.book.new_job(&text, &lead, now);
                let out = j.start(&owner, &team, &rules, now);
                // the first message goes through the same line as every other: queued now, typed by the heartbeat
                j.busy.remove(&out.to);
                j.next.insert(0, trivet::jobs::Next { from: "you".into(), to: out.to.clone(), text: out.text, due: now, task: "plan the job".into(), ..Default::default() });
                (j.id, j.title.clone())
            });
            if save_code {
                match git::start(&repo, id, &title) {
                    Ok(b) => with(|s| if let Some(j) = s.book.get(id) { j.branch = Some(b) }),
                    Err(e) => with(|s| if let Some(j) = s.book.get(id) {
                        j.events.push(trivet::jobs::Event { kind: "problem".into(), at: now, from: "trivet".into(), text: format!("Code won't be saved for this job: {e}"), ..Default::default() });
                    }),
                }
            }
            with(|s| { let _ = s.book.save(); });
            emit_state();
            Ok(json!({"id": id}))
        }
        "team.send" => {
            let text = arg(a, "text").trim().to_string();
            if text.is_empty() {
                return Err("Type something to send first".into());
            }
            let to: Vec<String> = a["to"].as_array().map(|x| x.iter().filter_map(|y| y.as_str()).filter(|y| sites::site(y).is_some()).map(String::from).collect()).unwrap_or_default();
            if to.is_empty() {
                return Err("Pick who it goes to".into());
            }
            let hand = a["hand"] == true;
            let has_job = with(|s| s.book.current().is_some());
            if !has_job {
                // no job yet: this starts one, led by the first one picked
                return handle(app, "job.start", &json!({"text": text, "to": to[0]}));
            }
            with(|s| {
                let owner = s.owner.clone();
                if let Some(j) = s.book.current() {
                    j.say(&to, &text, &owner, hand, now);
                }
                let _ = s.book.save();
            });
            emit_state();
            Ok(Value::Null)
        }
        "job.hold" | "job.send" | "job.pause" | "job.resume" | "job.stop" | "job.retry" => {
            let id = a["id"].as_u64();
            with(|s| {
                let j = match id { Some(i) => s.book.get(i), None => s.book.current() };
                if let Some(j) = j {
                    match method {
                        "job.hold" => j.hold(),
                        "job.send" => j.send_now(now),
                        "job.pause" => j.pause(),
                        "job.resume" => j.resume(now),
                        "job.stop" => j.stop(now),
                        _ => j.retry(now),
                    }
                }
                if method == "job.stop" {
                    for sp in s.spots.values_mut() {
                        sp.typing = None;
                    }
                }
                let _ = s.book.save();
            });
            emit_state();
            Ok(Value::Null)
        }
        "job.sendback" => {
            let id = a["id"].as_u64().unwrap_or(0);
            let to = arg(a, "to").to_string();
            let text = arg(a, "text").trim().to_string();
            if text.is_empty() {
                return Err("Say what should change first".into());
            }
            if sites::site(&to).is_none() {
                return Err("Pick who it goes back to".into());
            }
            with(|s| {
                let owner = s.owner.clone();
                if let Some(j) = s.book.get(id) {
                    j.send_back(&to, &text, &owner, now);
                }
                let _ = s.book.save();
                s.details.remove(&id);
            });
            emit_state();
            Ok(Value::Null)
        }
        "job.approve" => {
            let id = a["id"].as_u64().unwrap_or(0);
            let (b, title) = with(|s| s.book.get(id).map(|j| (j.branch.clone(), j.title.clone()))).ok_or("That job isn't there anymore")?;
            let mut b = b.ok_or("This job has no branch: there's nothing to merge. Its answers are in each AI's chat.")?;
            let said = git::approve(&mut b, id, &title)?;
            with(|s| {
                if let Some(j) = s.book.get(id) {
                    j.branch = Some(b);
                    j.state = "approved".into();
                    j.events.push(trivet::jobs::Event { kind: "note".into(), at: now, from: "you".into(), text: format!("Approved. {said}"), ..Default::default() });
                }
                let _ = s.book.save();
                s.details.remove(&id);
            });
            emit_state();
            Ok(json!({"said": said}))
        }
        "job.get" => {
            let id = a["id"].as_u64().unwrap_or(0);
            let j = with(|s| s.book.get(id).cloned()).ok_or("That job isn't there anymore")?;
            let mut v = job_view(&j, now);
            if let Some(b) = &j.branch {
                let ci = git::ci(b);
                let answers: String = j.events.iter().filter(|e| e.kind == "answer").map(|e| e.full.clone()).collect::<Vec<_>>().join("\n");
                v["changes"] = json!(git::changes(b));
                v["checks"] = json!(git::checks(b, &ci, &answers));
                v["web"] = json!(git::web_url(&b.remote, &b.branch));
                v["repoName"] = json!(std::path::Path::new(&b.repo).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                v["ci"] = ci;
            }
            Ok(v)
        }
        "job.answer" => {
            let id = a["id"].as_u64().unwrap_or(0);
            let at = a["at"].as_i64().unwrap_or(0);
            let t = with(|s| s.book.get(id).and_then(|j| j.events.iter().find(|e| e.at == at && e.kind == "answer").map(|e| e.full.clone())));
            Ok(json!({"text": t.unwrap_or_default()}))
        }
        "ci.picture" => {
            let id = a["id"].as_u64().unwrap_or(0);
            let run_id = a["run"].as_i64().unwrap_or(0);
            let b = with(|s| s.book.get(id).and_then(|j| j.branch.clone())).ok_or("No branch")?;
            match git::ci_picture(&b, run_id) {
                Some(p) => {
                    let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
                    Ok(json!({"src": format!("data:image/png;base64,{}", b64(&bytes)), "name": p.file_name().map(|n| n.to_string_lossy().to_string())}))
                }
                None => Ok(json!({"src": null})),
            }
        }
        "repo.pick" => {
            use tauri_plugin_dialog::DialogExt;
            let start = with(|s| s.settings["repo"].as_str().unwrap_or("").to_string());
            let mut d = app.dialog().file().set_title("The git checkout Trivet saves jobs' code in");
            d = d.set_directory(if start.is_empty() { trivet::home() } else { PathBuf::from(start) });
            let Some(p) = d.blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok(Value::Null) };
            let info = git::info(&p.to_string_lossy());
            if info["ok"] != true {
                return Err(info["why"].as_str().unwrap_or("That folder can't be used").to_string());
            }
            let mut m = Map::new();
            m.insert("repo".into(), json!(info["path"]));
            let v = settings::set(&m)?;
            with(|s| s.settings = v);
            emit_state();
            Ok(info)
        }
        "repo.clear" => {
            let mut m = Map::new();
            m.insert("repo".into(), json!(""));
            let v = settings::set(&m)?;
            with(|s| s.settings = v);
            emit_state();
            Ok(Value::Null)
        }
        "rules.read" => {
            let r = read_rules(a["path"].as_str())?;
            with(|s| s.settings = settings::read());
            emit_state();
            Ok(json!({"count": r}))
        }
        "readers.check" => {
            let acts = with(|s| s.settings["spots"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str()).map(|id| Act::Eval(label(id), "window.__trivet && window.__trivet.check()".into())).collect::<Vec<_>>());
            run(acts);
            Ok(Value::Null)
        }
        "clear" => {
            clear_all(app);
            Ok(Value::Null)
        }
        "setup" => {
            let done = a["done"] == true;
            with(|s| s.show_setup = !done);
            if done {
                let mut m = Map::new();
                m.insert("setupDone".into(), json!(true));
                let v = settings::set(&m)?;
                with(|s| s.settings = v);
            }
            emit_state();
            Ok(Value::Null)
        }
        "said" => {
            with(|s| s.said.clear());
            emit_state();
            Ok(Value::Null)
        }
        "open" => {
            let u = arg(a, "url");
            if !(u.starts_with("https://") || u.starts_with("http://")) {
                return Err("Only web addresses open from here".into());
            }
            std::process::Command::new("xdg-open").arg(u).spawn().map(|_| Value::Null).map_err(|e| format!("Couldn't open it: {e}"))
        }
        "store" => {
            spawn_sh("PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-store-app --app trivet").map_err(|_| "The Hearth Store isn't on this PC".to_string())?;
            Ok(Value::Null)
        }
        "settings.app" => {
            let page = arg(a, "page").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>();
            spawn_sh(&format!("PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-settings-app --page {page}")).map_err(|_| "Hearth Settings isn't on this PC".to_string())?;
            Ok(Value::Null)
        }
        "copy" => {
            let t = arg(a, "text").to_string();
            let mut c = std::process::Command::new("wl-copy").stdin(std::process::Stdio::piped()).spawn().map_err(|_| "Couldn't copy it (wl-copy isn't on this PC)".to_string())?;
            if let Some(mut i) = c.stdin.take() {
                let _ = i.write_all(t.as_bytes());
            }
            let _ = c.wait();
            Ok(Value::Null)
        }
        "ui.open" => {
            let _ = app.emit_to("ui", "trivet://open", a.clone());
            Ok(Value::Null)
        }
        "focus.ui" => {
            run(vec![Act::Focus("ui".into())]);
            Ok(Value::Null)
        }
        _ => Err(format!("Trivet doesn't know {method}")),
    }
}

fn spawn_sh(cmd: &str) -> std::io::Result<()> {
    std::process::Command::new("sh").args(["-c", cmd]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|_| ())
}

fn spot_op(app: &AppHandle, id: &str, op: &str, a: &Value) -> Result<Value, String> {
    if sites::site(id).is_none() {
        return Err("Which AI?".into());
    }
    let l = label(id);
    let now = now_ms();
    let acts: Vec<Act> = with(|s| {
        let mut acts = vec![Act::Emit];
        let sp = s.spots.entry(id.to_string()).or_default();
        match op {
            "reload" => acts.push(Act::Eval(l.clone(), "location.reload()".into())),
            "newchat" => acts.push(Act::Navigate(l.clone(), sites::address(id, true))),
            "home" => acts.push(Act::Navigate(l.clone(), sites::address(id, false))),
            "expand" => s.expanded = if s.expanded.as_deref() == Some(id) { None } else { Some(id.to_string()) },
            "popout" => acts.push(Act::Popout(id.to_string())),
            "focus" => acts.push(Act::Focus(l.clone())),
            "signin" => {
                sp.signing = true;
                sp.signing_at = now;
                sp.skipped = false;
                acts.push(Act::Navigate(l.clone(), sites::address(id, false)));
            }
            "cancel" => sp.signing = false,
            "skip" => {
                sp.skipped = true;
                sp.signing = false;
            }
            "giveback" => {
                sp.stepped = false;
                acts.push(Act::Focus("ui".into()));
            }
            "stepin" => sp.stepped = true,
            "showbox" => {
                sp.pointing = true;
                acts.push(Act::Focus(l.clone()));
                acts.push(Act::Eval(l.clone(), "window.__trivet && window.__trivet.point(true)".into()));
            }
            "stoppoint" => {
                sp.pointing = false;
                acts.push(Act::Eval(l.clone(), "window.__trivet && window.__trivet.point(false)".into()));
            }
            "show" => {
                let mid = a["mid"].as_i64().unwrap_or(0);
                let chat = a["chat"].as_str().unwrap_or("").to_string();
                if !chat.is_empty() && chat != sp.url && sites::page_is(id, &chat) {
                    acts.push(Act::Navigate(l.clone(), chat));
                }
                acts.push(Act::Eval(l.clone(), format!("setTimeout(function(){{window.__trivet && window.__trivet.show({mid})}}, 1200)")));
                s.expanded = None;
            }
            "signout" => {}
            "move" => {
                let dir = a["dir"].as_i64().unwrap_or(1);
                let mut order: Vec<Value> = s.settings["spots"].as_array().cloned().unwrap_or_default();
                if let Some(i) = order.iter().position(|x| x == id) {
                    let j = (i as i64 + dir).clamp(0, 2) as usize;
                    order.swap(i, j);
                    let mut m = Map::new();
                    m.insert("spots".into(), json!(order));
                    match settings::set(&m) {
                        Ok(v) => s.settings = v,
                        Err(e) => s.said = e,
                    }
                }
            }
            _ => {}
        }
        let _ = now;
        acts
    });
    run(acts);
    if op == "signout" {
        reset_profile(app, id);
    }
    Ok(Value::Null)
}

/// Signs a spot out of Trivet: its webview goes, its web profile (cookies, storage) is deleted, a fresh one opens.
fn reset_profile(app: &AppHandle, id: &str) {
    if let Some(w) = app.get_webview(&label(id)) {
        let _ = w.close();
    }
    std::thread::sleep(Duration::from_millis(400));
    let _ = std::fs::remove_dir_all(sites::profile(id));
    with(|s| {
        let sp = s.spots.entry(id.to_string()).or_default();
        *sp = Spot { id: id.to_string(), ..Default::default() };
    });
    make_spot(app, id);
}

fn clear_all(app: &AppHandle) {
    for id in sites::IDS {
        reset_profile(app, id);
    }
    with(|s| s.said = "Signed all three out of Trivet. Your chats stay on each AI's site.".into());
    emit_state();
}

/// The house rules from CLAUDE.md (the given file, the checkout's own, or ~/hearth-os's). Ok: how many were read.
fn read_rules(path: Option<&str>) -> Result<usize, String> {
    let s = settings::read();
    let mut tries: Vec<PathBuf> = vec![];
    if let Some(p) = path.filter(|p| !p.is_empty()) {
        tries.push(PathBuf::from(p));
    }
    if let Some(f) = s["rulesFrom"].as_str().filter(|p| !p.is_empty()) {
        tries.push(PathBuf::from(f));
    }
    if let Some(r) = s["repo"].as_str().filter(|p| !p.is_empty()) {
        tries.push(PathBuf::from(r).join("CLAUDE.md"));
    }
    for d in ["hearth-os", "Projects/hearth-os", "src/hearth-os", "code/hearth-os", "GitHub/hearth-os"] {
        tries.push(trivet::home().join(d).join("CLAUDE.md"));
    }
    let Some(file) = tries.into_iter().find(|p| p.is_file()) else {
        return Err("Trivet couldn't find hearth-os's CLAUDE.md. Choose the checkout Trivet saves code in (Settings › Trivet), then try again.".into());
    };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("Couldn't read {}: {e}", file.display()))?;
    let r = rules::from_claude_md(&text);
    if r.is_empty() {
        return Err(format!("{} has no rules Trivet can read; your house rules stay as they are", file.display()));
    }
    let mut m = Map::new();
    m.insert("rules".into(), json!(r));
    m.insert("rulesFrom".into(), json!(file.to_string_lossy()));
    m.insert("rulesUpdated".into(), json!(now_ms()));
    settings::set(&m)?;
    Ok(r.len())
}

fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

// ---------------------------------------------------------------- the person's look, text size and motion

fn text_scale() -> f64 {
    if let Some(v) = std::env::var("HEARTH_TEXT_SCALE").ok().and_then(|v| v.parse::<f64>().ok()) {
        return v.clamp(1.0, 1.5);
    }
    let p = trivet::config_dir().join("nimbus/accessibility.json");
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["textScale"].as_f64()).filter(|f| f.is_finite()).unwrap_or(1.0).clamp(1.0, 1.5)
}

fn reduce_motion() -> bool {
    if let Ok(v) = std::env::var("HEARTH_REDUCE_MOTION") {
        return v == "1";
    }
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| trivet::home().join(".local/share"));
    std::fs::read(base.join("nimbus/desktop.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| v["reduceMotion"] == true).unwrap_or(false)
}

/// The look for Trivet's own page only (never the chats: their own look stays theirs).
fn look_css() -> String {
    let rm = reduce_motion();
    format!(
        "{}\n:root:root{{--ts:{};--quick:{};--normal:{};--slow:{}}}",
        apptheme::page_css(),
        text_scale(),
        if rm { "0ms" } else { "140ms" },
        if rm { "0ms" } else { "180ms" },
        if rm { "0ms" } else { "260ms" }
    )
}

fn look_js() -> String {
    let css = look_css();
    format!(
        "(function(){{var c={};function put(){{var r=document.documentElement;if(!r)return false;var s=document.getElementById('hearth-theme');if(!s){{s=document.createElement('style');s.id='hearth-theme';(document.head||r).appendChild(s);}}s.textContent=c;r.classList.toggle('hearth-light',/color-scheme:\\s*light/.test(c));r.classList.toggle('reduce-motion',{});return true;}}window.__hearthLook=function(x){{c=x;put();}};if(!put())document.addEventListener('DOMContentLoaded',put);document.addEventListener('DOMContentLoaded',put);}})();",
        js_str(&css),
        reduce_motion()
    )
}

fn watch_look(app: AppHandle) {
    std::thread::spawn(move || {
        let stamp = || apptheme::css_path().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok());
        let mut last = stamp();
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            let now = stamp();
            if now != last {
                last = now;
                if let Some(w) = app.get_webview("ui") {
                    let css = look_css();
                    let _ = w.eval(format!("window.__hearthLook && window.__hearthLook({})", js_str(&css)).as_str());
                }
            }
        }
    });
}

// ---------------------------------------------------------------- one window

fn socket() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("hearth").join("trivet.sock")
}

fn hand_over(args: &[String]) -> bool {
    match UnixStream::connect(socket()) {
        Ok(mut s) => {
            let line = args.iter().skip(1).map(|a| a.replace(['\n', ' '], "")).collect::<Vec<_>>().join(" ");
            let _ = s.write_all(format!("open {line}\n").as_bytes());
            true
        }
        Err(_) => false,
    }
}

fn listen(app: AppHandle) {
    let p = socket();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
    }
    let _ = std::fs::remove_file(&p);
    let Ok(l) = UnixListener::bind(&p) else { return };
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(s).read_line(&mut line);
            let w: Vec<String> = line.split_whitespace().map(String::from).collect();
            if w.first().map(|x| x.as_str()) != Some("open") {
                continue;
            }
            let a = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(win) = a.get_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            });
            open_args(&app, &w[1..]);
        }
    });
}

/// What a start asked for (--page, --job, --check, --show-box, --signin), for this window.
fn open_args(app: &AppHandle, w: &[String]) {
    let val = |k: &str| w.iter().position(|x| x == k).and_then(|i| w.get(i + 1)).cloned();
    if let Some(p) = val("--page") {
        let _ = app.emit_to("ui", "trivet://open", json!({"page": p, "job": val("--job")}));
    }
    if w.iter().any(|x| x == "--check") {
        let _ = app.emit_to("ui", "trivet://open", json!({"page": "settings"}));
        let _ = handle(app, "readers.check", &Value::Null);
    }
    if let Some(id) = val("--show-box") {
        let _ = spot_op(app, &id, "showbox", &Value::Null);
        let _ = app.emit_to("ui", "trivet://open", json!({"page": "spots"}));
    }
    if w.iter().any(|x| x == "--clear-now") {
        clear_all(app);
    }
    if w.iter().any(|x| x == "--signin") {
        let _ = handle(app, "setup", &json!({"done": false}));
        let _ = app.emit_to("ui", "trivet://open", json!({"page": "spots"}));
    }
}

/// CI's pictures only (HEARTH_TRIVET_SCRIPT, never set on a PC): the same calls the page makes, at set times after
/// the window opens, so each board's state is reached the way the owner would reach it.
fn script(app: &AppHandle) {
    let Some(p) = std::env::var_os("HEARTH_TRIVET_SCRIPT") else { return };
    let steps: Vec<Value> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let app = app.clone();
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let logf = trivet::data_dir().join("trivet.log");
        for s in steps {
            // "when": wait (up to 3 minutes) for a line in Trivet's log; "wait": then this long; "at": since the start
            if let Some(w) = s["when"].as_str() {
                let until = std::time::Instant::now() + Duration::from_secs(180);
                while !std::fs::read_to_string(&logf).map(|t| t.contains(w)).unwrap_or(false) && std::time::Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(300));
                }
                log(&format!("script: saw “{w}”"));
            }
            if let Some(at) = s["at"].as_u64() {
                let el = t0.elapsed().as_millis() as u64;
                if at > el {
                    std::thread::sleep(Duration::from_millis(at - el));
                }
            }
            std::thread::sleep(Duration::from_millis(s["wait"].as_u64().unwrap_or(0)));
            if let Some(argv) = s["run"].as_array() {
                let v: Vec<String> = argv.iter().filter_map(|x| x.as_str().map(String::from)).collect();
                if let Some((p, rest)) = v.split_first() {
                    let ok = std::process::Command::new(p).args(rest).status().map(|st| st.success()).unwrap_or(false);
                    log(&format!("script: ran {p} → {ok}"));
                }
                continue;
            }
            let m = s["call"].as_str().unwrap_or("");
            if m.is_empty() {
                continue;
            }
            let r = handle(&app, m, &s["args"]);
            log(&format!("script: {m} → {}", match &r { Ok(_) => "ok".to_string(), Err(e) => e.clone() }));
        }
    });
}

fn run_window() {
    let args: Vec<String> = std::env::args().collect();
    if hand_over(&args) {
        return;
    }
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    let fullscreen = args.iter().any(|a| a == "--fullscreen");
    let mut spots = BTreeMap::new();
    for id in sites::IDS {
        spots.insert(id.to_string(), Spot { id: id.to_string(), ..Default::default() });
    }
    *ST.lock().unwrap_or_else(|p| p.into_inner()) = Some(St {
        settings: settings::read(),
        book: Book::load(),
        spots,
        rects: BTreeMap::new(),
        expanded: None,
        show_setup: false,
        owner: owner_name(),
        said: String::new(),
        game_mode: !apptheme::desktop_size(),
        details: BTreeMap::new(),
        focus_ui: true,
        page: args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).filter(|p| ["spots", "team", "jobs", "settings"].contains(&p.as_str())).cloned().unwrap_or_else(|| "spots".into()),
        last_sites_file: 0,
    });
    // a job that was mid-typing when Trivet closed waits for the owner (nothing is typed by itself on start)
    with(|s| {
        for j in s.book.jobs.iter_mut().filter(|j| j.state == "running") {
            j.busy.clear();
            j.pause();
        }
    });
    let start_args = args.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(apptheme::edit_plugin())
        .invoke_handler(tauri::generate_handler![call, spot_report])
        .setup(move |app| {
            let _ = APP.set(app.handle().clone());
            if let Ok(s) = std::env::var("HEARTH_TRIVET_SITES") {
                // CI's stand-in pages (never set on a PC): their address may use the one call too
                if let Ok(v) = serde_json::from_str::<Value>(&s) {
                    let mut cap = tauri::ipc::CapabilityBuilder::new("stand-ins").permission("allow-spot-report");
                    for id in sites::IDS {
                        cap = cap.webview(label(id));
                        if let Some(u) = v[id].as_str() {
                            if let Some(i) = u.find("://").and_then(|i| u[i + 3..].find('/').map(|j| i + 3 + j)) {
                                cap = cap.remote(format!("{}/*", &u[..i]));
                            }
                        }
                    }
                    let _ = app.add_capability(cap);
                }
            }
            listen(app.handle().clone());
            let (w0, h0) = (1600.0, 1000.0);
            let win = WindowBuilder::new(app, "main").title("Trivet").inner_size(w0, h0).min_inner_size(720.0, 480.0).decorations(false).fullscreen(fullscreen).visible(true).build()?;
            fit_to_screen(&win);
            let size = win.inner_size()?.to_logical::<f64>(win.scale_factor().unwrap_or(1.0));
            let ui = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())).initialization_script(&format!("{}\n{}", look_js(), apptheme::edit_script())).auto_resize();
            win.add_child(ui, LogicalPosition::new(0.0, 0.0), size)?;
            let h = app.handle().clone();
            win.on_window_event(move |e| if let tauri::WindowEvent::Destroyed = e {
                let _ = std::fs::remove_file(socket());
                h.exit(0);
            });
            watch_look(app.handle().clone());
            let h = app.handle().clone();
            let a2 = start_args.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                for id in sites::IDS {
                    make_spot(&h, id);
                }
                open_args(&h, &a2[1..]);
                script(&h);
                loop {
                    std::thread::sleep(Duration::from_millis(1000));
                    let acts = tick();
                    run(acts);
                }
            });
            Ok(())
        })
        .run(apptheme::named(tauri::generate_context!()))
        .expect("Trivet couldn't start");
    let _ = std::fs::remove_file(socket());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("Trivet {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--read-rules") {
        match read_rules(args.get(i + 1).map(|s| s.as_str())) {
            Ok(n) => println!("{n} house rules read"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--clear") {
        if hand_over(&["".to_string(), "--clear-now".to_string()]) {
            return;
        }
        let _ = std::fs::remove_dir_all(trivet::data_dir().join("profiles"));
        println!("Signed all three out of Trivet on this PC.");
        return;
    }
    run_window();
}
