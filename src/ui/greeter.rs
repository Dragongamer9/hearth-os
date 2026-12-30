//! Lumen's login screen. Lumen runs it as the greetd greeter (`lumen --greeter`),
//! dressed in the same colours and wallpaper as the desktop of whoever last
//! changed them, and talks to greetd over its JSON IPC to sign people in.

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use super::{
    Layer, Ui,
    canvas::{Align, Canvas, Symbol, Weight},
    hash_of, solid,
};
use crate::{render::LumenElement, theme::Color};

/// Where the desktop leaves its theme for the greeter, and where the greeter
/// remembers the last user and session.
pub const SHARED_DIR: &str = "/var/lib/lumen";
const LAST_FILE: &str = "greeter-last";

const FIELD_W: f32 = 340.0;
const FIELD_H: f32 = 48.0;
const AVATAR: f32 = 136.0;
const SHAKE: Duration = Duration::from_millis(420);
const FADE_IN: Duration = Duration::from_millis(500);
const FADE_OUT: Duration = Duration::from_millis(220);

#[derive(Debug, Clone)]
pub struct User {
    pub name: String,
    pub full_name: String,
}

#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub id: String,
    pub name: String,
    pub exec: Vec<String>,
    pub desktop_names: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GreetHit {
    Submit,
    Field,
    Session,
    Restart,
    Power,
    User(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Status {
    Idle,
    Busy,
    Error(String),
}

pub struct Greeter {
    pub users: Vec<User>,
    pub user: usize,
    pub sessions: Vec<SessionEntry>,
    pub session: usize,
    password: String,
    status: Status,
    error_at: Option<Instant>,
    opened: Instant,
    /// Signed in: fade out, then quit so greetd starts the session.
    pub done_at: Option<Instant>,
    results: Option<mpsc::Receiver<Result<(), String>>>,
}

impl Greeter {
    pub fn new() -> Greeter {
        let users = read_users();
        let sessions = read_sessions();
        let (last_user, last_session) = std::fs::read_to_string(last_path())
            .ok()
            .map(|t| {
                let mut lines = t.lines();
                (lines.next().unwrap_or("").to_string(), lines.next().unwrap_or("").to_string())
            })
            .unwrap_or_default();
        let user = users.iter().position(|u| u.name == last_user).unwrap_or(0);
        let session = sessions
            .iter()
            .position(|s| s.id == last_session)
            .or_else(|| sessions.iter().position(|s| s.id == "lumen"))
            .unwrap_or(0);
        Greeter {
            users,
            user,
            sessions,
            session,
            password: String::new(),
            status: Status::Idle,
            error_at: None,
            opened: Instant::now(),
            done_at: None,
            results: None,
        }
    }

    fn busy(&self) -> bool {
        self.status == Status::Busy || self.done_at.is_some()
    }

    pub fn type_text(&mut self, text: &str) {
        if self.busy() {
            return;
        }
        self.password.push_str(text);
        if matches!(self.status, Status::Error(_)) {
            self.status = Status::Idle;
        }
    }

    pub fn backspace(&mut self, word: bool) {
        if self.busy() {
            return;
        }
        if word {
            self.password.clear();
        } else {
            self.password.pop();
        }
    }

    pub fn clear(&mut self) {
        if !self.busy() {
            self.password.clear();
            self.status = Status::Idle;
        }
    }

    pub fn cycle_user(&mut self, delta: i32) {
        if self.busy() || self.users.is_empty() {
            return;
        }
        let n = self.users.len() as i32;
        self.user = (self.user as i32 + delta).rem_euclid(n) as usize;
        self.password.clear();
        self.status = Status::Idle;
    }

    pub fn cycle_session(&mut self) {
        if !self.busy() && !self.sessions.is_empty() {
            self.session = (self.session + 1) % self.sessions.len();
        }
    }

    /// Starts signing in on a worker thread; poll with `poll`.
    pub fn submit(&mut self) {
        if self.busy() {
            return;
        }
        let (Some(user), Some(session)) = (self.users.get(self.user), self.sessions.get(self.session)) else {
            self.fail("No user or session to sign in to".into());
            return;
        };
        self.status = Status::Busy;
        let username = user.name.clone();
        let password = std::mem::take(&mut self.password);
        let cmd = session.exec.clone();
        let env = vec![
            "XDG_SESSION_TYPE=wayland".to_string(),
            format!("XDG_SESSION_DESKTOP={}", session.id),
            format!("XDG_CURRENT_DESKTOP={}", session.desktop_names),
        ];
        let (tx, rx) = mpsc::channel();
        self.results = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(sign_in(&username, &password, cmd, env));
        });
    }

    fn fail(&mut self, message: String) {
        self.status = Status::Error(message);
        self.error_at = Some(Instant::now());
        self.password.clear();
    }

    /// Picks up the sign-in result. True once the greeter should quit.
    pub fn poll(&mut self) -> bool {
        if let Some(rx) = &self.results
            && let Ok(result) = rx.try_recv()
        {
            self.results = None;
            match result {
                Ok(()) => {
                    self.done_at = Some(Instant::now());
                    let (u, s) = (&self.users[self.user].name, &self.sessions[self.session].id);
                    let _ = std::fs::write(last_path(), format!("{u}\n{s}\n"));
                }
                Err(e) => self.fail(e),
            }
        }
        self.done_at.is_some_and(|t| t.elapsed() >= FADE_OUT)
    }

    pub fn animating(&self) -> bool {
        self.opened.elapsed() < FADE_IN
            || self.error_at.is_some_and(|t| t.elapsed() < SHAKE)
            || self.status == Status::Busy
            || self.done_at.is_some()
    }
}

fn last_path() -> std::path::PathBuf {
    // The greeter user's home (greetd's state dir) is writable; fall back to /tmp.
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .filter(|h| h.is_dir())
        .unwrap_or_else(|| "/tmp".into())
        .join(LAST_FILE)
}

/// People who can sign in: regular accounts with a real shell.
fn read_users() -> Vec<User> {
    let text = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let mut users: Vec<User> = text
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split(':').collect();
            if f.len() < 7 {
                return None;
            }
            let uid: u32 = f[2].parse().ok()?;
            let shell = f[6];
            if !(1000..60000).contains(&uid) || shell.ends_with("nologin") || shell.ends_with("false") {
                return None;
            }
            let full = f[4].split(',').next().unwrap_or("").trim();
            Some(User {
                name: f[0].to_string(),
                full_name: if full.is_empty() { f[0].to_string() } else { full.to_string() },
            })
        })
        .collect();
    if users.is_empty() && let Ok(name) = std::env::var("USER") {
        // Nested testing: show whoever is running it.
        users.push(User { full_name: name.clone(), name });
    }
    users
}

/// Wayland sessions from the usual .desktop locations, Lumen first.
fn read_sessions() -> Vec<SessionEntry> {
    let mut out: Vec<SessionEntry> = Vec::new();
    for dir in ["/usr/local/share/wayland-sessions", "/usr/share/wayland-sessions"] {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let id = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            if out.iter().any(|s| s.id == id) {
                continue;
            }
            if let Some(s) = parse_session(&path, id) {
                out.push(s);
            }
        }
    }
    out.sort_by_key(|s| s.id != "lumen");
    out
}

fn parse_session(path: &Path, id: String) -> Option<SessionEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    let (mut name, mut exec, mut desktop) = (None, None, None);
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "Name" => name = Some(v.trim().to_string()),
                "Exec" => exec = Some(v.trim().to_string()),
                "DesktopNames" => desktop = Some(v.trim().trim_end_matches(';').replace(';', ":")),
                "Hidden" | "NoDisplay" if v.trim() == "true" => return None,
                _ => {}
            }
        }
    }
    let exec = split_exec(&exec?);
    if exec.is_empty() {
        return None;
    }
    Some(SessionEntry {
        name: name.unwrap_or_else(|| id.clone()),
        desktop_names: desktop.unwrap_or_else(|| id.clone()),
        id,
        exec,
    })
}

/// Splits a desktop-entry Exec line into arguments (quotes respected, field codes dropped).
fn split_exec(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args.retain(|a| !(a.len() == 2 && a.starts_with('%')));
    args
}

// --- greetd IPC: u32 native-endian length, then a JSON object. ---

fn send(stream: &mut UnixStream, msg: &serde_json::Value) -> Result<(), String> {
    let body = msg.to_string();
    stream
        .write_all(&(body.len() as u32).to_ne_bytes())
        .and_then(|_| stream.write_all(body.as_bytes()))
        .map_err(|e| format!("Lost the login service: {e}"))
}

fn recv(stream: &mut UnixStream) -> Result<serde_json::Value, String> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).map_err(|e| format!("Lost the login service: {e}"))?;
    let mut body = vec![0u8; u32::from_ne_bytes(len) as usize];
    stream.read_exact(&mut body).map_err(|e| format!("Lost the login service: {e}"))?;
    serde_json::from_slice(&body).map_err(|e| format!("Bad reply from the login service: {e}"))
}

fn sign_in(username: &str, password: &str, cmd: Vec<String>, env: Vec<String>) -> Result<(), String> {
    let Some(sock) = std::env::var_os("GREETD_SOCK") else {
        // Not under greetd (nested testing): accept the password "lumen".
        std::thread::sleep(Duration::from_millis(600));
        return if password == "lumen" { Ok(()) } else { Err("Incorrect password".into()) };
    };
    let mut stream = UnixStream::connect(sock).map_err(|e| format!("Can't reach the login service: {e}"))?;
    send(&mut stream, &serde_json::json!({"type": "create_session", "username": username}))?;
    let mut answered = false;
    loop {
        let reply = recv(&mut stream)?;
        match reply["type"].as_str() {
            Some("auth_message") => {
                let kind = reply["auth_message_type"].as_str().unwrap_or("");
                let response = match kind {
                    "secret" | "visible" if !answered => {
                        answered = true;
                        serde_json::json!(password)
                    }
                    "info" | "error" => serde_json::Value::Null,
                    // A second prompt (2FA etc.) isn't something this screen can ask for.
                    _ => {
                        let _ = send(&mut stream, &serde_json::json!({"type": "cancel_session"}));
                        let _ = recv(&mut stream);
                        return Err(reply["auth_message"].as_str().unwrap_or("Unsupported sign-in step").trim().to_string());
                    }
                };
                send(&mut stream, &serde_json::json!({"type": "post_auth_message_response", "response": response}))?;
            }
            Some("success") => {
                send(&mut stream, &serde_json::json!({"type": "start_session", "cmd": cmd, "env": env}))?;
                let reply = recv(&mut stream)?;
                return match reply["type"].as_str() {
                    Some("success") => Ok(()),
                    _ => Err(reply["description"].as_str().unwrap_or("Couldn't start the session").to_string()),
                };
            }
            _ => {
                let _ = send(&mut stream, &serde_json::json!({"type": "cancel_session"}));
                let _ = recv(&mut stream);
                let auth = reply["error_type"].as_str() == Some("auth_error");
                return Err(if auth {
                    "Incorrect password".to_string()
                } else {
                    reply["description"].as_str().unwrap_or("Sign-in failed").to_string()
                });
            }
        }
    }
}

/// The geometry everything is laid out from, in output-local logical pixels.
struct Layout {
    cx: f32,
    avatar_cy: f32,
    field: (f32, f32),
    session: (f32, f32, f32, f32),
    restart: (f32, f32),
    power: (f32, f32),
    users_y: f32,
}

fn layout(w: f32, h: f32, session_w: f32) -> Layout {
    let cx = w / 2.0;
    let avatar_cy = h / 2.0 - 110.0;
    let field = (cx - FIELD_W / 2.0, avatar_cy + AVATAR / 2.0 + 84.0);
    let by = h - 52.0;
    Layout {
        cx,
        avatar_cy,
        field,
        power: (w - 52.0, by),
        restart: (w - 108.0, by),
        session: (w - 136.0 - session_w, by - 22.0, session_w, 44.0),
        users_y: field.1 + FIELD_H + 64.0,
    }
}

fn session_chip_w(ui: &Ui, name: &str) -> f32 {
    Canvas::text_width(&ui.fonts, name, 14.0, Weight::Medium) + 60.0
}

// Rasterize only the control that changed, never a full-screen login image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum GreeterPart { Clock, Identity, Field, Users, Footer }
impl GreeterPart {
    const ALL: [Self; 5] = [Self::Clock, Self::Identity, Self::Field, Self::Users, Self::Footer];
    fn rect(self, w: f32, h: f32, session_w: f32, users: usize) -> Rectangle<i32, Logical> {
        let l = layout(w, h, session_w);
        let (x, y, width, height) = match self {
            Self::Clock => (32.0, h - 194.0, (w - 64.0).min(760.0), 166.0),
            Self::Identity => (l.cx - 300.0, l.avatar_cy - 76.0, 600.0, 216.0),
            Self::Field => (l.field.0 - 32.0, l.field.1 - 4.0, FIELD_W + 64.0, FIELD_H + 52.0),
            Self::Users => (l.cx - users as f32 * 30.0 - 4.0, l.users_y - 28.0, users as f32 * 60.0 + 8.0, 56.0),
            Self::Footer => (l.session.0 - 4.0, h - 78.0, w - l.session.0 - 24.0, 52.0),
        };
        Rectangle::new((x.floor() as i32, y.floor() as i32).into(), (width.ceil().max(1.0) as i32, height.ceil() as i32).into())
    }
    fn hover(self, hover: Option<GreetHit>) -> Option<GreetHit> {
        hover.filter(|hit| matches!((self, hit),
            (Self::Field, GreetHit::Field | GreetHit::Submit)
            | (Self::Users, GreetHit::User(_))
            | (Self::Footer, GreetHit::Session | GreetHit::Restart | GreetHit::Power)))
    }
}

impl Ui {
    pub fn greeter_hit(&self, g: &Greeter, output: Rectangle<i32, Logical>, pos: Point<f64, Logical>) -> Option<GreetHit> {
        let local = pos - output.loc.to_f64();
        let (x, y) = (local.x as f32, local.y as f32);
        let name = g.sessions.get(g.session).map(|s| s.name.as_str()).unwrap_or("");
        let l = layout(output.size.w as f32, output.size.h as f32, session_chip_w(self, name));
        let near = |(cx, cy): (f32, f32), r: f32| (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
        if near(l.power, 22.0) {
            return Some(GreetHit::Power);
        }
        if near(l.restart, 22.0) {
            return Some(GreetHit::Restart);
        }
        let (sx, sy, sw, sh) = l.session;
        if x >= sx && x <= sx + sw && y >= sy && y <= sy + sh {
            return Some(GreetHit::Session);
        }
        let (fx, fy) = l.field;
        if y >= fy && y <= fy + FIELD_H {
            if x >= fx + FIELD_W - FIELD_H && x <= fx + FIELD_W {
                return Some(GreetHit::Submit);
            }
            if x >= fx && x <= fx + FIELD_W {
                return Some(GreetHit::Field);
            }
        }
        if g.users.len() > 1 {
            for (i, ux) in user_chip_xs(g.users.len(), l.cx).into_iter().enumerate() {
                if near((ux, l.users_y), 26.0) {
                    return Some(GreetHit::User(i));
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn greeter_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        g: &Greeter,
        output_name: &str,
        output: Rectangle<i32, Logical>,
        scale: f64,
        hover: Option<GreetHit>,
        out: &mut Vec<LumenElement>,
    ) {
        let (w, h) = (output.size.w as f32, output.size.h as f32);
        let clock = chrono::Local::now();
        let time = clock.format("%-I:%M").to_string();
        let date = clock.format("%A, %B %-d").to_string();
        let shake = g
            .error_at
            .map(|t| super::anim_t(t, SHAKE))
            .filter(|t| *t < 1.0)
            .map(|t| ((t * std::f64::consts::PI * 7.0).sin() * 14.0 * (1.0 - t)) as i32)
            .unwrap_or(0);
        let busy_phase = (g.status == Status::Busy).then(|| (g.opened.elapsed().as_millis() / 120 % 8) as u8);
        let fade_in = super::Curve::DECELERATE.at(super::anim_t(g.opened, FADE_IN)) as f32;
        let fade_out = g.done_at.map(|t| 1.0 - super::anim_t(t, FADE_OUT) as f32).unwrap_or(1.0);
        let alpha = fade_in * fade_out;
        let rise = (1.0 - fade_in as f64) * 24.0;
        let name = g.sessions.get(g.session).map(|s| s.name.as_str()).unwrap_or("No sessions");
        let session_w = session_chip_w(self, name);
        for part in GreeterPart::ALL {
            if part == GreeterPart::Users && g.users.len() <= 1 { continue; }
            let rect = part.rect(w, h, session_w, g.users.len());
            let hover = part.hover(hover);
            let content = match part {
                GreeterPart::Clock => hash_of(&(&time, &date)),
                GreeterPart::Identity => hash_of(&g.user),
                GreeterPart::Field => hash_of(&(g.password.chars().count(), &g.status, busy_phase, hover)),
                GreeterPart::Users => hash_of(&(g.user, hover)),
                GreeterPart::Footer => hash_of(&(g.session, hover)),
            };
            let key = hash_of(&(content, rect.size.w, rect.size.h, (scale * 1000.0) as i64));
            let cache_key = format!("{output_name}/greeter/{part:?}");
            if self.overlays.get(&cache_key).and_then(|v| v.first()).is_none_or(|l| l.key != key) {
                let c = self.draw_greeter(g, w, h, scale as f32, &time, &date, busy_phase, hover, part);
                self.overlays.insert(cache_key.clone(), vec![Layer::from_canvas(&c, rect, key)]);
            }
            if let Some(e) = self.overlays.get(&cache_key).and_then(|v| v.first()).and_then(|l| {
                let dx = if matches!(part, GreeterPart::Identity | GreeterPart::Field) { shake as f64 } else { 0.0 };
                l.element(renderer, output.loc, scale, alpha, (rect.loc - l.rect.loc).to_f64() + Point::from((dx, rise)))
            }) { out.push(e); }
        }
        out.push(solid(&mut self.scrim, output, scale, Color::rgba(0.0, 0.0, 0.0, 0.32 * alpha)));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_greeter(
        &mut self,
        g: &Greeter,
        w: f32,
        h: f32,
        scale: f32,
        time: &str,
        date: &str,
        busy_phase: Option<u8>,
        hover: Option<GreetHit>,
        part: GreeterPart,
    ) -> Canvas {
        let p = self.palette.clone();
        let fonts = self.fonts.clone();
        let session_name = g.sessions.get(g.session).map(|s| s.name.clone()).unwrap_or_else(|| "No sessions".into());
        let session_w = session_chip_w(self, &session_name);
        let rect = part.rect(w, h, session_w, g.users.len());
        let (ox, oy) = (rect.loc.x as f32, rect.loc.y as f32);
        let mut c = Canvas::new(rect.size.w as f32, rect.size.h as f32, scale);
        let white = Color::rgba(1.0, 1.0, 1.0, 1.0);
        let soft = Color::rgba(1.0, 1.0, 1.0, 0.72);

        let mut l = layout(w, h, session_w);
        l.cx -= ox; l.avatar_cy -= oy;
        l.field.0 -= ox; l.field.1 -= oy;
        l.session.0 -= ox; l.session.1 -= oy;
        l.restart.0 -= ox; l.restart.1 -= oy;
        l.power.0 -= ox; l.power.1 -= oy;
        l.users_y -= oy;

        // Clock, lock-screen style, bottom left.
        if part == GreeterPart::Clock {
            c.text(&fonts, time, 56.0 - ox, h - 132.0 - oy, 88.0, Weight::Regular, Align::Start, white);
            c.text(&fonts, date, 60.0 - ox, h - 66.0 - oy, 24.0, Weight::Regular, Align::Start, soft);

        }
        let cx = l.cx;
        if part == GreeterPart::Identity {
            // Avatar and name.
            let user = g.users.get(g.user);
            c.circle(cx, l.avatar_cy, AVATAR / 2.0 + 3.0, p.primary.with_alpha(0.55));
            c.circle(cx, l.avatar_cy, AVATAR / 2.0, p.primary_container);
            let initial: String = user
                .map(|u| u.full_name.chars().next().unwrap_or('?').to_uppercase().collect())
                .unwrap_or_else(|| "?".into());
            c.text(&fonts, &initial, cx, l.avatar_cy, 56.0, Weight::Medium, Align::Center, p.on_primary_container);
            let name = user.map(|u| u.full_name.as_str()).unwrap_or("No users");
            c.text(&fonts, name, cx, l.avatar_cy + AVATAR / 2.0 + 36.0, 30.0, Weight::Medium, Align::Center, white);

        }
        if part == GreeterPart::Field {
            // Password field with the submit button inside its right end.
            let (fx, fy) = l.field;
            let error = matches!(g.status, Status::Error(_));
            let field_hover = matches!(hover, Some(GreetHit::Field));
            c.rounded_rect(fx, fy, FIELD_W, FIELD_H, FIELD_H / 2.0, p.surface_container_high.with_alpha(0.92));
            let outline = if error { p.error } else if field_hover { p.outline } else { p.primary.with_alpha(0.8) };
            c.rounded_rect_outline(fx, fy, FIELD_W, FIELD_H, FIELD_H / 2.0, 2.0, outline);
            let mid = fy + FIELD_H / 2.0;
            let n = g.password.chars().count();
            if n == 0 && g.status != Status::Busy {
                c.text(&fonts, "Password", fx + 32.0, mid, 15.0, Weight::Regular, Align::Start, p.on_surface_variant);
            } else {
                // Dots, keeping the newest visible when there are many.
                let max = ((FIELD_W - FIELD_H - 40.0) / 16.0) as usize;
                for i in 0..n.min(max) {
                    c.circle(fx + 30.0 + i as f32 * 16.0, mid, 4.5, p.on_surface);
                }
            }
            if n > 0 || g.status == Status::Idle {
                let caret_x = fx + 24.0 + n.min(((FIELD_W - FIELD_H - 40.0) / 16.0) as usize) as f32 * 16.0;
                c.rounded_rect(caret_x, mid - 11.0, 2.0, 22.0, 1.0, p.primary);
            }
            let (bx, by) = (fx + FIELD_W - FIELD_H / 2.0, mid);
            let submit_hover = hover == Some(GreetHit::Submit);
            let (accent, on_accent) = p.accent_fill();
            let bg = if submit_hover { accent.layer(on_accent, 0.12) } else { accent };
            c.circle(bx, by, FIELD_H / 2.0 - 5.0, bg);
            match busy_phase {
                // A ring of dots chasing round while greetd checks the password.
                Some(phase) => {
                    for i in 0..8u8 {
                        let a = i as f32 / 8.0 * std::f32::consts::TAU;
                        let alpha = if (i + 8 - phase) % 8 < 3 { 1.0 } else { 0.35 };
                        c.circle(bx + a.cos() * 9.0, by + a.sin() * 9.0, 2.2, on_accent.with_alpha(alpha));
                    }
                }
                None => c.symbol(Symbol::ArrowRight, bx, by, 20.0, on_accent),
            }
            let status = match &g.status {
                Status::Error(e) => Some((e.as_str(), p.error)),
                Status::Busy => Some(("Signing in…", soft)),
                Status::Idle => None,
            };
            if let Some((text, color)) = status {
                c.text(&fonts, text, cx, fy + FIELD_H + 28.0, 14.0, Weight::Medium, Align::Center, color);
            }

        }
        // Other people on this PC.
        if part == GreeterPart::Users && g.users.len() > 1 {
            for (i, ux) in user_chip_xs(g.users.len(), l.cx).into_iter().enumerate() {
                let selected = i == g.user;
                let hovered = hover == Some(GreetHit::User(i));
                let bg = if selected { p.primary_container } else { p.surface_container_high.with_alpha(0.85) };
                c.circle(ux, l.users_y, 24.0, if hovered { bg.layer(p.on_surface, 0.12) } else { bg });
                let ch: String = g.users[i].full_name.chars().next().unwrap_or('?').to_uppercase().collect();
                let fg = if selected { p.on_primary_container } else { p.on_surface };
                c.text(&fonts, &ch, ux, l.users_y, 18.0, Weight::Medium, Align::Center, fg);
            }
        }

        if part == GreeterPart::Footer {
            // Session chooser and power buttons, bottom right.
            let (sx, sy, sw, sh) = l.session;
            let chip = p.surface_container_high.with_alpha(0.85);
            let chip_hover = |hit| if hover == Some(hit) { chip.layer(p.on_surface, 0.12) } else { chip };
            c.rounded_rect(sx, sy, sw, sh, sh / 2.0, chip_hover(GreetHit::Session));
            c.symbol(Symbol::Monitor, sx + 24.0, sy + sh / 2.0, 18.0, p.on_surface);
            c.text(&fonts, &session_name, sx + 44.0, sy + sh / 2.0, 14.0, Weight::Medium, Align::Start, p.on_surface);
            for (hit, sym, (x, y)) in [(GreetHit::Restart, Symbol::Restart, l.restart), (GreetHit::Power, Symbol::Power, l.power)] {
                c.circle(x, y, 22.0, chip_hover(hit));
                c.symbol(sym, x, y, 18.0, p.on_surface);
            }
        }
        c
    }
}

fn user_chip_xs(n: usize, cx: f32) -> Vec<f32> {
    let gap = 60.0;
    let start = cx - (n as f32 - 1.0) * gap / 2.0;
    (0..n).map(|i| start + i as f32 * gap).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review_ui() -> Ui {
        let config = crate::config::Config::default();
        let seed = Color::from_u8(0, 120, 215);
        let theme = crate::theme::Theme { palette: crate::theme::Palette::windows(seed, true),
            seed, dark: true, radius: 12.0, wallpaper: None };
        Ui::new(&config, &theme)
    }

    #[test]
    fn password_updates_and_hover_are_local_to_their_controls() {
        let rect = GreeterPart::Field.rect(1920.0, 1080.0, 160.0, 2);
        assert!(rect.size.w * rect.size.h < 1920 * 1080 / 40);
        assert_eq!(GreeterPart::Field.hover(Some(GreetHit::Session)), None);
        assert_eq!(GreeterPart::Footer.hover(Some(GreetHit::Field)), None);
        assert_eq!(GreeterPart::Field.hover(Some(GreetHit::Submit)), Some(GreetHit::Submit));
        let mut ui = review_ui();
        let mut g = Greeter::new();
        g.password = "test input".into();
        let canvas = ui.draw_greeter(&g, 1920.0, 1080.0, 2.0, "1:23", "Tuesday, October 27", None, None, GreeterPart::Field);
        assert_eq!(canvas.physical_size(), (rect.size.w * 2, rect.size.h * 2));
    }

    #[test]
    #[ignore = "writes optional prompt review images and reports raster timings"]
    fn review_layers() {
        let directory = std::env::var_os("LUMEN_PROMPT_REVIEW_DIR").unwrap();
        let directory = std::path::Path::new(&directory);
        std::fs::create_dir_all(directory).unwrap();
        let mut ui = review_ui();
        let mut g = Greeter::new();
        g.users = vec![User { name: "test".into(), full_name: "Test user".into() }, User { name: "other".into(), full_name: "Other user".into() }];
        g.user = 0; g.session = 0;
        g.sessions = vec![SessionEntry { id: "lumen".into(), name: "Lumen".into(), exec: vec![], desktop_names: "Lumen".into() }];
        for (name, status) in [("idle", Status::Idle), ("busy", Status::Busy), ("error", Status::Error("Incorrect password".into()))] {
            g.status = status; g.password = "test".into();
            let mut image = resvg::tiny_skia::Pixmap::new(3840, 2160).unwrap();
            image.fill(resvg::tiny_skia::Color::from_rgba8(30, 35, 48, 255));
            let sw = session_chip_w(&ui, "Lumen");
            for part in GreeterPart::ALL {
                let rect = part.rect(1920.0, 1080.0, sw, g.users.len());
                let c = ui.draw_greeter(&g, 1920.0, 1080.0, 2.0, "1:23", "Tuesday, October 27", (g.status == Status::Busy).then_some(2), None, part);
                image.draw_pixmap(rect.loc.x * 2, rect.loc.y * 2, c.pixmap.as_ref(), &Default::default(), Default::default(), None);
            }
            image.save_png(directory.join(format!("greeter-{name}.png"))).unwrap();
        }
        let start = Instant::now();
        for _ in 0..100 {
            let _ = ui.draw_greeter(&g, 1920.0, 1080.0, 2.0, "1:23", "Tuesday, October 27", None, None, GreeterPart::Field);
        }
        println!("4K greeter password raster average: {:?}", start.elapsed() / 100);
    }

    #[test]
    fn exec_lines() {
        assert_eq!(split_exec("/usr/bin/startplasma-wayland"), vec!["/usr/bin/startplasma-wayland"]);
        assert_eq!(
            split_exec("/usr/libexec/plasma-dbus-run-session-if-needed /usr/bin/startplasma-wayland %U"),
            vec!["/usr/libexec/plasma-dbus-run-session-if-needed", "/usr/bin/startplasma-wayland"]
        );
        assert_eq!(split_exec(r#"sh -c "exec \"lumen\" --tty""#), vec!["sh", "-c", r#"exec "lumen" --tty"#]);
    }
}
