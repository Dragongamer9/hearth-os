//! Seeing and using the screen, for what has no tool of its own: a picture of the screen, the open windows, and a
//! pointer, keys and typing that reach every window the way the person's own mouse and keyboard do (the owner's
//! list, Dec 8, 2026: "Anything Chris can do at the PC, Claude can do for him"). Desktop Mode (labwc): the picture is
//! taken with grim, typing and keys go through wtype (both are in Hearth OS), and the pointer is a virtual one made
//! through the kernel (/dev/uinput, as the controller mouse is). Looking is free; clicking, typing and keys go
//! through `tools::make_change` like every change. Game Mode isn't built yet, and each tool says so there.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

/// The longest side of the picture an AI is shown (bigger screens are made smaller; clicks are scaled back).
const LONGEST: u32 = 1568;

/// A PNG's width and height, from its first bytes.
pub fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || b[..8] != [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] || &b[12..16] != b"IHDR" {
        return None;
    }
    let n = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (w, h) = (n(16), n(20));
    (w > 0 && h > 0).then_some((w, h))
}

/// The size the picture is shown at (never bigger than the screen itself), and how much smaller that is.
pub fn shown(w: u32, h: u32) -> (u32, u32, f64) {
    let long = w.max(h);
    if long <= LONGEST {
        return (w, h, 1.0);
    }
    let s = LONGEST as f64 / long as f64;
    (((w as f64) * s).round().max(1.0) as u32, ((h as f64) * s).round().max(1.0) as u32, s)
}

fn state_dir() -> PathBuf {
    hearth_ui::paths::home().join(".local/state/nimbus/helper/screen")
}

fn tool(name: &str, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new(name).args(args).envs(super::session::env()).output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("This needs {name}, which isn't on this PC."),
        _ => format!("{name} couldn't be started: {e}"),
    })
}

/// Where the Mantel in use keeps its helpers: the session's own word ($HEARTH_SHELL_DIR), else the Hearth Store's
/// copy when there's one that may be used (hearth-part, as Mantel itself starts), else the one built into Hearth OS.
/// An AI app often starts the helper with none of the session's variables.
pub fn mantel_dir() -> std::path::PathBuf {
    const BUILT_IN: &str = "/usr/share/nimbus/desktop/shell";
    if let Some(d) = std::env::var_os("HEARTH_SHELL_DIR").map(std::path::PathBuf::from).filter(|d| d.is_dir()) {
        return d;
    }
    Command::new("/usr/libexec/hearth/hearth-part").args(["path", "mantel", BUILT_IN]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()
        .filter(|o| o.status.success())
        .map(|o| std::path::PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| std::path::PathBuf::from(BUILT_IN))
}

/// The screens as Hearth sees them (Mantel's own hearth-screens, the one source for screens.json): each screen's
/// name, size, refresh rate, scale, place, which is the main one, which is a cooler's little screen, and what is
/// saved for it. Never KDE's kscreen-doctor: KDE is retired, and it hung for over 100 seconds when a chat on the
/// owner's PC called it (Dec 8, 2026). Stopped after 10 seconds if it doesn't answer.
pub fn screens(_: &Value) -> Result<Value, String> {
    let helper = mantel_dir().join("hearth-screens").to_string_lossy().to_string();
    if !std::path::Path::new(&helper).is_file() {
        return Ok(json!({"found": false, "why": "Hearth's screen tool isn't on this PC (it comes with Mantel, Desktop Mode)."}));
    }
    let mut child = match Command::new("python3").arg(&helper).arg("get").envs(super::session::env()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) => return Ok(json!({"found": false, "why": format!("Hearth's screen tool couldn't be started: {e}")})),
    };
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > std::time::Duration::from_secs(10) => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(json!({"found": false, "why": "Hearth's screen tool didn't answer in 10 seconds, so it was stopped."}));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Ok(json!({"found": false, "why": format!("Hearth's screen tool couldn't be waited for: {e}")})),
        }
    }
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        use std::io::Read;
        let _ = out.read_to_string(&mut text);
    }
    match serde_json::from_str::<Value>(text.trim()) {
        Ok(v) => Ok(json!({"found": true, "screens": v, "note": "To change a screen use hearth-screens (python3 <its folder>/hearth-screens --help through run_command), never kscreen-doctor or xrandr: Hearth keeps what it sets in screens.json."})),
        Err(_) => Ok(json!({"found": false, "why": "Hearth's screen tool answered with something that couldn't be read. In Game Mode there's one screen and Steam sets it."})),
    }
}

fn said(o: &std::process::Output) -> String {
    let t = String::from_utf8_lossy(&o.stderr).trim().to_string();
    if t.is_empty() { format!("exit code {}", o.status.code().map(|c| c.to_string()).unwrap_or_else(|| "none".into())) } else { t.chars().take(300).collect() }
}

/// A picture of the whole screen. When it can't be taken (no grim, Game Mode, no desktop at all) it still answers,
/// saying why, like every looking tool.
pub fn screenshot(_: &Value) -> Result<Value, String> {
    let no = |why: String| Ok(json!({"pictured": false, "why": why}));
    let dir = state_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return no(format!("couldn't make room for the picture: {e}"));
    }
    let (full, pic, png) = (dir.join("full.png"), dir.join("screen.jpg"), dir.join("screen.png"));
    let full_s = full.to_string_lossy().to_string();
    let o = match tool("grim", &["-t", "png", "-l", "1", full_s.as_str()]) {
        Ok(o) => o,
        Err(e) => return no(e),
    };
    if !o.status.success() {
        return no(format!("The screen couldn't be pictured ({}). This works in Desktop Mode; Game Mode isn't built yet.", said(&o)));
    }
    let head = std::fs::read(&full).unwrap_or_default();
    let _ = std::fs::remove_file(&full);
    let Some((w, h)) = png_size(&head) else { return no("the picture that came back isn't a picture".into()) };
    let (sw, sh, scale) = shown(w, h);
    let pic_s = pic.to_string_lossy().to_string();
    let scale_s = format!("{scale:.4}");
    // A small JPEG; a grim made without JPEG ("jpeg support disabled", the owner's Legion Go, Dec 9, 2026) gives a PNG
    // instead, so a picture always comes back and click has one to go by.
    let _ = std::fs::remove_file(&pic);
    let _ = std::fs::remove_file(&png);
    let pic = match tool("grim", &["-t", "jpeg", "-q", "80", "-s", scale_s.as_str(), pic_s.as_str()]) {
        Ok(o) if o.status.success() => pic,
        Ok(o) if said(&o).to_lowercase().contains("jpeg") => {
            let png_s = png.to_string_lossy().to_string();
            match tool("grim", &["-t", "png", "-l", "3", "-s", scale_s.as_str(), png_s.as_str()]) {
                Ok(o) if o.status.success() => png,
                Ok(o) => return no(format!("The screen couldn't be pictured ({}).", said(&o))),
                Err(e) => return no(e),
            }
        }
        Ok(o) => return no(format!("The screen couldn't be pictured ({}).", said(&o))),
        Err(e) => return no(e),
    };
    let state = json!({"shown_width": sw, "shown_height": sh, "screen_width": w, "screen_height": h, "at": hearth_ui::time::now()});
    if let Err(e) = std::fs::write(dir.join("last.json"), state.to_string()) {
        return no(format!("the picture's size couldn't be kept: {e}"));
    }
    Ok(json!({
        "pictured": true,
        "picture_file": pic,
        "width": sw,
        "height": sh,
        "screen": format!("{w} x {h}"),
        "how_to_click": "click takes x and y in this picture's own pixels (0,0 is the top left); take a new picture after anything changes",
    }))
}

/// The last picture's size: what a click's x and y are measured in.
fn last_size() -> Result<(f64, f64), String> {
    let t = std::fs::read_to_string(state_dir().join("last.json")).map_err(|_| "Take a screenshot first: a click's x and y are places in that picture.".to_string())?;
    let v: Value = serde_json::from_str(&t).map_err(|_| "Take a screenshot again: the last one's size couldn't be read.".to_string())?;
    let (w, h) = (v["shown_width"].as_f64().unwrap_or(0.0), v["shown_height"].as_f64().unwrap_or(0.0));
    let age = hearth_ui::time::now() - v["at"].as_i64().unwrap_or(0);
    if w < 1.0 || h < 1.0 {
        return Err("Take a screenshot again: the last one's size couldn't be read.".into());
    }
    if age > 600 {
        return Err("The last screenshot is more than 10 minutes old; take a new one so the click lands where you mean.".into());
    }
    Ok((w, h))
}

/// A place in the picture as the virtual pointer's own numbers (0 to 32767 across the whole screen).
pub fn to_pointer(x: f64, y: f64, w: f64, h: f64) -> Option<(i32, i32)> {
    if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
        return None;
    }
    let f = |v: f64, of: f64| (((v + 0.5) / of) * 32767.0).round().clamp(0.0, 32767.0) as i32;
    Some((f(x, w), f(y, h)))
}

/// Mantel's answer as JSON. `qs ipc call` can print the object as it is, as a JSON string holding it, or with a line
/// of its own before it (the owner's Legion Go, Dec 9, 2026: "Mantel's answer couldn't be read"): all three are read.
pub fn mantel_json(text: &str) -> Option<Value> {
    let t = text.trim();
    let obj = |v: Value| if v.is_object() { Some(v) } else { None };
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        if let Some(s) = v.as_str() {
            return serde_json::from_str::<Value>(s).ok().and_then(obj);
        }
        return obj(v);
    }
    let start = t.find('{')?;
    let end = t.rfind('}')?;
    serde_json::from_str::<Value>(t.get(start..=end)?).ok().and_then(obj)
}

pub fn list_windows(_: &Value) -> Result<Value, String> {
    let o = match tool("hearth-mantel-ipc", &["call", "winlist", "state"]) {
        Ok(o) if o.status.success() => o,
        Ok(o) => return Ok(json!({"found": false, "why": format!("Mantel didn't answer ({}). The open windows are listed in Desktop Mode.", said(&o)), "windows": []})),
        Err(e) => return Ok(json!({"found": false, "why": e, "windows": []})),
    };
    let text = String::from_utf8_lossy(&o.stdout);
    let v = mantel_json(&text).ok_or_else(|| format!("Mantel's answer couldn't be read (it said: {}).", text.trim().chars().take(160).collect::<String>()))?;
    let windows: Vec<Value> = v["windows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|w| json!({"title": w["title"], "app": w["appId"], "in_front": w["activated"], "minimized": w["minimized"], "maximized": w["maximized"], "fullscreen": w["fullscreen"]}))
        .collect();
    Ok(json!({"found": true, "in_front": v["active"], "count": windows.len(), "windows": windows}))
}

fn window_asked(args: &Value) -> Result<(String, &'static str), String> {
    let title = args.get("title").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| "\"title\" is missing (a window's title, exactly as list_windows gives it)".to_string())?;
    let what = match args.get("do").and_then(Value::as_str).unwrap_or("").trim().to_lowercase().as_str() {
        "front" | "activate" | "focus" => "activate",
        "close" => "close",
        "minimize" => "minimize",
        "maximize" => "maximize",
        "restore" => "restore",
        _ => return Err("\"do\" is one of: front, close, minimize, maximize, restore".into()),
    };
    Ok((title.to_string(), what))
}

pub fn window_do_plan(args: &Value) -> Result<Plan, String> {
    let (title, what) = window_asked(args)?;
    let words = match what {
        "activate" => "Brought to the front",
        "close" => "Closed",
        "minimize" => "Minimized",
        "maximize" => "Maximized",
        _ => "Restored",
    };
    Ok(Plan { what: format!("{words}: the window \u{201c}{title}\u{201d}"), undo: Undo::Nothing { why: "a window is put back by hand".into() } })
}

pub fn window_do(args: &Value) -> Result<Value, String> {
    let (title, what) = window_asked(args)?;
    let o = tool("hearth-mantel-ipc", &["call", "winlist", "act", title.as_str(), what])?;
    let answer = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if !o.status.success() || answer != "true" {
        return Err(format!("No window with exactly that title was found (list_windows shows them). Mantel said: {}", if answer.is_empty() { said(&o) } else { answer }));
    }
    Ok(json!({"window": title, "did": what}))
}

/// "ctrl+shift+t", "Enter", "alt+F4" as what wtype is given. The last part is the key; the ones before are held.
pub fn key_args(combo: &str) -> Result<Vec<String>, String> {
    let parts: Vec<&str> = combo.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let Some((key, mods)) = parts.split_last() else { return Err("\"keys\" is missing (like Enter, ctrl+s or alt+F4)".into()) };
    if combo.trim() == "+" || combo.len() > 60 {
        return Err("that isn't a key".into());
    }
    let mut held = Vec::new();
    for m in mods {
        held.push(match m.to_lowercase().as_str() {
            "ctrl" | "control" => "ctrl",
            "alt" => "alt",
            "shift" => "shift",
            "super" | "win" | "windows" | "meta" | "logo" => "logo",
            other => return Err(format!("\"{other}\" isn't a key to hold (ctrl, alt, shift or super)")),
        });
    }
    let low = key.to_lowercase();
    let name: String = match low.as_str() {
        "enter" | "return" => "Return".into(),
        "esc" | "escape" => "Escape".into(),
        "tab" => "Tab".into(),
        "space" => "space".into(),
        "backspace" => "BackSpace".into(),
        "delete" | "del" => "Delete".into(),
        "insert" => "Insert".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" | "pgup" => "Prior".into(),
        "pagedown" | "pgdn" => "Next".into(),
        "printscreen" => "Print".into(),
        f if f.len() >= 2 && f.starts_with('f') && f[1..].parse::<u8>().map(|n| (1..=12).contains(&n)).unwrap_or(false) => format!("F{}", &f[1..]),
        one if one.chars().count() == 1 && !one.chars().any(|c| c.is_control() || c.is_whitespace()) => key.to_string(),
        other => return Err(format!("\"{other}\" isn't a key the helper knows (Enter, Esc, Tab, Space, Backspace, Delete, the arrows, Home, End, PageUp, PageDown, F1 to F12, or one character)")),
    };
    let mut out = Vec::new();
    for m in &held {
        out.push("-M".to_string());
        out.push(m.to_string());
    }
    out.push("-k".into());
    out.push(name);
    for m in held.iter().rev() {
        out.push("-m".to_string());
        out.push(m.to_string());
    }
    Ok(out)
}

pub fn press_keys_plan(args: &Value) -> Result<Plan, String> {
    let keys = args.get("keys").and_then(Value::as_str).unwrap_or("").trim();
    key_args(keys)?;
    let low = keys.to_lowercase().replace(' ', "");
    if ["ctrl+alt+delete", "ctrl+alt+del", "ctrl+alt+backspace"].contains(&low.as_str()) || (low.starts_with("ctrl+alt+f") && low.len() <= 11) {
        return Err("That would leave or end the desktop session. The helper doesn't press it.".into());
    }
    Ok(Plan { what: format!("Pressed {keys}"), undo: Undo::Nothing { why: "a key press isn't taken back by Hearth".into() } })
}

pub fn press_keys(args: &Value) -> Result<Value, String> {
    let keys = args.get("keys").and_then(Value::as_str).unwrap_or("").trim();
    let a = key_args(keys)?;
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = tool("wtype", &refs)?;
    if !o.status.success() {
        return Err(format!("The keys couldn't be pressed ({}). This works in Desktop Mode; Game Mode isn't built yet.", said(&o)));
    }
    Ok(json!({"pressed": keys}))
}

fn text_asked(args: &Value) -> Result<&str, String> {
    let t = args.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| "\"text\" is missing".to_string())?;
    if t.chars().count() > 4000 {
        return Err("that's more than 4,000 characters; type it in parts".into());
    }
    if t.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err("text is letters, numbers, signs, new lines and tabs only".into());
    }
    Ok(t)
}

pub fn type_text_plan(args: &Value) -> Result<Plan, String> {
    let t = text_asked(args)?;
    let short: String = t.chars().take(60).collect();
    Ok(Plan { what: format!("Typed {} characters: \u{201c}{}{}\u{201d}", t.chars().count(), short.replace('\n', " "), if t.chars().count() > 60 { "…" } else { "" }), undo: Undo::Nothing { why: "typed text isn't taken back by Hearth".into() } })
}

pub fn type_text(args: &Value) -> Result<Value, String> {
    let t = text_asked(args)?;
    let o = tool("wtype", &["--", t])?;
    if !o.status.success() {
        return Err(format!("The text couldn't be typed ({}). This works in Desktop Mode; Game Mode isn't built yet.", said(&o)));
    }
    Ok(json!({"typed": t.chars().count()}))
}

// ------------------------------------------------------------------ the pointer

mod pointer {
    use std::sync::Mutex;

    const EV_SYN: u16 = 0;
    pub const EV_KEY: u16 = 1;
    pub const EV_REL: u16 = 2;
    pub const EV_ABS: u16 = 3;
    pub const ABS_X: u16 = 0;
    pub const ABS_Y: u16 = 1;
    pub const REL_HWHEEL: u16 = 6;
    pub const REL_WHEEL: u16 = 8;
    pub const BTN_LEFT: u16 = 0x110;
    pub const BTN_RIGHT: u16 = 0x111;
    pub const BTN_MIDDLE: u16 = 0x112;
    const UI_DEV_CREATE: u64 = 0x5501;
    const UI_DEV_DESTROY: u64 = 0x5502;
    const UI_DEV_SETUP: u64 = 0x405c_5503;
    const UI_ABS_SETUP: u64 = 0x401c_5504;
    const UI_SET_EVBIT: u64 = 0x4004_5564;
    const UI_SET_KEYBIT: u64 = 0x4004_5565;
    const UI_SET_RELBIT: u64 = 0x4004_5566;
    const UI_SET_ABSBIT: u64 = 0x4004_5567;

    #[repr(C)]
    struct Setup {
        bustype: u16,
        vendor: u16,
        product: u16,
        version: u16,
        name: [u8; 80],
        ff_effects_max: u32,
    }
    #[repr(C)]
    struct AbsSetup {
        code: u16,
        value: i32,
        minimum: i32,
        maximum: i32,
        fuzz: i32,
        flat: i32,
        resolution: i32,
    }

    pub struct Dev {
        fd: i32,
    }

    impl Dev {
        fn open() -> Result<Dev, String> {
            let path = std::ffi::CString::new("/dev/uinput").map_err(|e| e.to_string())?;
            // SAFETY: plain system calls on a file this function opens and owns; every struct handed to the kernel
            // is laid out as the kernel's own and lives until the call returns.
            unsafe {
                let fd = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK);
                if fd < 0 {
                    return Err(format!("The helper's pointer couldn't be made (/dev/uinput: {}). Clicking works for the person signed in at the PC, in Desktop Mode.", std::io::Error::last_os_error()));
                }
                let ok = |r: i32| if r < 0 { Err(format!("The helper's pointer couldn't be made: {}", std::io::Error::last_os_error())) } else { Ok(()) };
                let made = (|| -> Result<(), String> {
                    for e in [EV_KEY, EV_REL, EV_ABS, EV_SYN] {
                        ok(libc::ioctl(fd, UI_SET_EVBIT as _, e as libc::c_int))?;
                    }
                    for k in [BTN_LEFT, BTN_RIGHT, BTN_MIDDLE] {
                        ok(libc::ioctl(fd, UI_SET_KEYBIT as _, k as libc::c_int))?;
                    }
                    for r in [REL_WHEEL, REL_HWHEEL] {
                        ok(libc::ioctl(fd, UI_SET_RELBIT as _, r as libc::c_int))?;
                    }
                    for a in [ABS_X, ABS_Y] {
                        ok(libc::ioctl(fd, UI_SET_ABSBIT as _, a as libc::c_int))?;
                        let s = AbsSetup { code: a, value: 0, minimum: 0, maximum: 32767, fuzz: 0, flat: 0, resolution: 0 };
                        ok(libc::ioctl(fd, UI_ABS_SETUP as _, &s as *const AbsSetup))?;
                    }
                    let mut s = Setup { bustype: 0x06, vendor: 0x4845, product: 0x4c50, version: 1, name: [0; 80], ff_effects_max: 0 };
                    let n = b"Hearth Helper pointer";
                    s.name[..n.len()].copy_from_slice(n);
                    ok(libc::ioctl(fd, UI_DEV_SETUP as _, &s as *const Setup))?;
                    ok(libc::ioctl(fd, UI_DEV_CREATE as _))
                })();
                if let Err(e) = made {
                    libc::close(fd);
                    return Err(e);
                }
                Ok(Dev { fd })
            }
        }
        pub fn emit(&self, kind: u16, code: u16, value: i32) {
            // the kernel's input_event on a 64-bit PC: 16 bytes of time (left at zero), then type, code, value
            let mut b = [0u8; 24];
            b[16..18].copy_from_slice(&kind.to_ne_bytes());
            b[18..20].copy_from_slice(&code.to_ne_bytes());
            b[20..24].copy_from_slice(&value.to_ne_bytes());
            // SAFETY: writes 24 bytes from a buffer that is 24 bytes long to a file this struct owns.
            unsafe {
                libc::write(self.fd, b.as_ptr() as *const libc::c_void, b.len());
            }
        }
        pub fn sync(&self) {
            self.emit(EV_SYN, 0, 0);
        }
    }

    impl Drop for Dev {
        fn drop(&mut self) {
            // SAFETY: the file is this struct's own and is closed exactly once.
            unsafe {
                libc::ioctl(self.fd, UI_DEV_DESTROY as _);
                libc::close(self.fd);
            }
        }
    }

    static DEV: Mutex<Option<Dev>> = Mutex::new(None);

    /// Uses the pointer, making it the first time (the desktop needs a moment to notice a new one).
    pub fn with<R>(f: impl FnOnce(&Dev) -> R) -> Result<R, String> {
        let mut g = DEV.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            *g = Some(Dev::open()?);
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
        Ok(f(g.as_ref().expect("just made")))
    }

    /// Lets go of the pointer (a one-off command: the desktop needs a moment to take the last events in first).
    pub fn done() {
        std::thread::sleep(std::time::Duration::from_millis(150));
        *DEV.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Lets go of the virtual pointer before a one-off command ends (the connector keeps it for its whole run).
pub fn finish() {
    pointer::done();
}

fn nap(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

/// How a click is paced, in milliseconds. Events from one device reach the compositor in order, so the pauses only
/// have to be long enough for an app (or a game reading the buttons once a frame at 60 Hz) to see them: a whole
/// click is about 50 ms, more than 1,000 a minute (Hearth Pilot is to be faster than Skydive's ~300 a minute).
const NUDGE_MS: u64 = 4;
const SETTLE_MS: u64 = 12;
const HOLD_MS: u64 = 20;
const AFTER_MS: u64 = 16;

fn move_to(d: &pointer::Dev, px: i32, py: i32) {
    // a place the pointer is already at is not sent on by the kernel, so it is nudged first
    d.emit(pointer::EV_ABS, pointer::ABS_X, if px > 0 { px - 1 } else { px + 1 });
    d.emit(pointer::EV_ABS, pointer::ABS_Y, py);
    d.sync();
    nap(NUDGE_MS);
    d.emit(pointer::EV_ABS, pointer::ABS_X, px);
    d.emit(pointer::EV_ABS, pointer::ABS_Y, py);
    d.sync();
    nap(SETTLE_MS);
}

fn place(args: &Value) -> Result<(f64, f64, i32, i32), String> {
    let n = |k: &str| args.get(k).and_then(Value::as_f64).ok_or_else(|| format!("\"{k}\" is missing (a place in the last screenshot, in its own pixels)"));
    let (x, y) = (n("x")?, n("y")?);
    let (w, h) = last_size()?;
    let (px, py) = to_pointer(x, y, w, h).ok_or_else(|| format!("({x}, {y}) isn't inside the last screenshot, which is {w} x {h}."))?;
    Ok((x, y, px, py))
}

fn button(args: &Value) -> Result<(u16, &'static str), String> {
    match args.get("button").and_then(Value::as_str).unwrap_or("left").trim().to_lowercase().as_str() {
        "" | "left" => Ok((pointer::BTN_LEFT, "left")),
        "right" => Ok((pointer::BTN_RIGHT, "right")),
        "middle" => Ok((pointer::BTN_MIDDLE, "middle")),
        _ => Err("\"button\" is left, right or middle".into()),
    }
}

fn twice(args: &Value) -> bool {
    matches!(args.get("double"), Some(Value::Bool(true))) || args.get("double").and_then(Value::as_str).map(|s| matches!(s.trim().to_lowercase().as_str(), "yes" | "true" | "1")).unwrap_or(false)
}

pub fn click_plan(args: &Value) -> Result<Plan, String> {
    let (x, y, _, _) = place(args)?;
    let (_, name) = button(args)?;
    let on = args.get("on").and_then(Value::as_str).unwrap_or("").trim();
    let on: String = on.chars().take(80).collect();
    Ok(Plan {
        what: format!("{} at ({x:.0}, {y:.0}){}", match (name, twice(args)) { ("left", false) => "Clicked".to_string(), ("left", true) => "Double-clicked".to_string(), (b, _) => format!("Clicked the {b} button") }, if on.is_empty() { String::new() } else { format!(": {on}") }),
        undo: Undo::Nothing { why: "a click isn't taken back by Hearth".into() },
    })
}

/// A left click at a place on the whole screen given as a share of its width and height (0 to 1), with no
/// screenshot first: Hearth Pilot clicking a Hearth app's button where its map and Firebox say it is.
pub fn click_share(fx: f64, fy: f64) -> Result<(), String> {
    if !(0.0..1.0).contains(&fx) || !(0.0..1.0).contains(&fy) {
        return Err("that place isn't on the screen".into());
    }
    let (px, py) = ((fx * 32767.0).round() as i32, (fy * 32767.0).round() as i32);
    pointer::with(|d| {
        move_to(d, px, py);
        d.emit(pointer::EV_KEY, pointer::BTN_LEFT, 1);
        d.sync();
        nap(HOLD_MS);
        d.emit(pointer::EV_KEY, pointer::BTN_LEFT, 0);
        d.sync();
        nap(AFTER_MS);
    })
}

pub fn click(args: &Value) -> Result<Value, String> {
    let (x, y, px, py) = place(args)?;
    let (code, name) = button(args)?;
    let times = if twice(args) { 2 } else { 1 };
    pointer::with(|d| {
        move_to(d, px, py);
        for _ in 0..times {
            d.emit(pointer::EV_KEY, code, 1);
            d.sync();
            nap(HOLD_MS);
            d.emit(pointer::EV_KEY, code, 0);
            d.sync();
            nap(AFTER_MS);
        }
    })?;
    Ok(json!({"clicked": {"x": x, "y": y}, "button": name, "times": times, "next": "take a screenshot to see what it did"}))
}

fn scroll_asked(args: &Value) -> Result<(i32, bool), String> {
    let by = args.get("amount").and_then(Value::as_i64).unwrap_or(3);
    if !(1..=50).contains(&by) {
        return Err("\"amount\" is how many notches: 1 to 50".into());
    }
    match args.get("direction").and_then(Value::as_str).unwrap_or("").trim().to_lowercase().as_str() {
        "down" => Ok((-(by as i32), false)),
        "up" => Ok((by as i32, false)),
        "right" => Ok((by as i32, true)),
        "left" => Ok((-(by as i32), true)),
        _ => Err("\"direction\" is up, down, left or right".into()),
    }
}

pub fn scroll_plan(args: &Value) -> Result<Plan, String> {
    let (x, y, _, _) = place(args)?;
    scroll_asked(args)?;
    let dir = args.get("direction").and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
    Ok(Plan { what: format!("Scrolled {dir} at ({x:.0}, {y:.0})"), undo: Undo::Nothing { why: "scrolling isn't taken back by Hearth".into() } })
}

pub fn scroll(args: &Value) -> Result<Value, String> {
    let (x, y, px, py) = place(args)?;
    let (by, sideways) = scroll_asked(args)?;
    pointer::with(|d| {
        move_to(d, px, py);
        for _ in 0..by.abs() {
            d.emit(pointer::EV_REL, if sideways { pointer::REL_HWHEEL } else { pointer::REL_WHEEL }, by.signum());
            d.sync();
            nap(25);
        }
    })?;
    Ok(json!({"scrolled": {"x": x, "y": y}, "notches": by.abs(), "next": "take a screenshot to see where it is now"}))
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_click_takes_about_50_ms_so_pilot_beats_300_a_minute() {
        let click = super::NUDGE_MS + super::SETTLE_MS + super::HOLD_MS + super::AFTER_MS;
        assert!(click <= 60, "a click is paced at {click} ms; Hearth Pilot has to stay well past 300 clicks a minute");
        assert!(super::HOLD_MS >= 17, "the button is held at least one 60 Hz frame, so a game reading it once a frame sees it");
    }

    #[test]
    fn mantels_answer_is_read_in_every_form_qs_prints_it() {
        let want = json!({"windows": [{"title": "Steam"}]});
        assert_eq!(mantel_json(r#"{"windows":[{"title":"Steam"}]}"#), Some(want.clone()));
        assert_eq!(mantel_json(r#""{\"windows\":[{\"title\":\"Steam\"}]}""#), Some(want.clone()), "a JSON string holding it");
        assert_eq!(mantel_json("ipc: calling winlist.state\n{\"windows\":[{\"title\":\"Steam\"}]}\n"), Some(want));
        assert_eq!(mantel_json("no such target"), None);
        assert_eq!(mantel_json("[1,2]"), None);
    }
    use super::*;

    #[test]
    fn a_pictures_size_is_read_and_big_screens_are_shown_smaller() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend_from_slice(&3840u32.to_be_bytes());
        png.extend_from_slice(&2160u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((3840, 2160)));
        assert_eq!(png_size(b"not a picture at all, just words"), None);
        assert_eq!(png_size(&png[..20]), None);
        assert_eq!(shown(1920, 1080), (1568, 882, 1568.0 / 1920.0));
        assert_eq!(shown(1280, 800), (1280, 800, 1.0), "never made bigger");
        let (w, h, _) = shown(3840, 2160);
        assert_eq!((w, h), (1568, 882));
        assert_eq!(shown(1080, 1920).1, 1568, "a tall screen too");
    }

    #[test]
    fn a_place_in_the_picture_becomes_the_same_place_on_the_screen() {
        // the middle of any picture is the middle of the screen, whatever size it was shown at
        assert_eq!(to_pointer(784.0, 441.0, 1568.0, 882.0), Some((16394, 16402)));
        assert_eq!(to_pointer(0.0, 0.0, 1568.0, 882.0), Some((10, 19)));
        let (x, y) = to_pointer(1567.0, 881.0, 1568.0, 882.0).unwrap();
        assert!(x > 32740 && y > 32740 && x <= 32767 && y <= 32767);
        for bad in [(-1.0, 5.0), (1568.0, 5.0), (5.0, 882.0), (5.0, -0.5)] {
            assert_eq!(to_pointer(bad.0, bad.1, 1568.0, 882.0), None, "{bad:?} is outside the picture");
        }
    }

    #[test]
    fn keys_are_named_the_way_people_say_them() {
        let k = |s: &str| key_args(s).map(|v| v.join(" "));
        assert_eq!(k("Enter").unwrap(), "-k Return");
        assert_eq!(k("ctrl+s").unwrap(), "-M ctrl -k s -m ctrl");
        assert_eq!(k("Ctrl + Shift + T").unwrap(), "-M ctrl -M shift -k T -m shift -m ctrl");
        assert_eq!(k("alt+F4").unwrap(), "-M alt -k F4 -m alt");
        assert_eq!(k("super").unwrap_err().contains("isn't a key the helper knows"), true);
        assert_eq!(k("win+e").unwrap(), "-M logo -k e -m logo");
        assert_eq!(k("PageDown").unwrap(), "-k Next");
        assert_eq!(k("esc").unwrap(), "-k Escape");
        assert!(k("hyper+x").unwrap_err().contains("isn't a key to hold"));
        assert!(k("").unwrap_err().contains("is missing"));
        assert!(k("f13").unwrap_err().contains("isn't a key the helper knows"));
        assert!(press_keys_plan(&json!({"keys": "ctrl+alt+F2"})).unwrap_err().contains("leave or end the desktop session"));
        assert!(press_keys_plan(&json!({"keys": "ctrl+alt+delete"})).unwrap_err().contains("leave or end"));
        assert!(press_keys_plan(&json!({"keys": "ctrl+alt+t"})).is_ok());
    }

    #[test]
    fn a_click_needs_a_fresh_screenshot_and_a_place_inside_it() {
        let home = std::env::temp_dir().join(format!("hearth-helper-screen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        assert!(click_plan(&json!({"x": 10, "y": 10})).unwrap_err().contains("Take a screenshot first"));
        std::fs::create_dir_all(state_dir()).unwrap();
        let write = |at: i64| std::fs::write(state_dir().join("last.json"), json!({"shown_width": 1568, "shown_height": 882, "at": at}).to_string()).unwrap();
        write(hearth_ui::time::now());
        let p = click_plan(&json!({"x": 700, "y": 400, "on": "the Play button"})).unwrap();
        assert_eq!(p.what, "Clicked at (700, 400): the Play button");
        assert_eq!(click_plan(&json!({"x": 700, "y": 400, "double": true})).unwrap().what, "Double-clicked at (700, 400)");
        assert_eq!(click_plan(&json!({"x": 700, "y": 400, "button": "right"})).unwrap().what, "Clicked the right button at (700, 400)");
        assert!(click_plan(&json!({"x": 1568, "y": 400})).unwrap_err().contains("isn't inside the last screenshot"));
        assert!(click_plan(&json!({"x": 5})).unwrap_err().contains("\"y\" is missing"));
        assert!(click_plan(&json!({"x": 5, "y": 5, "button": "fourth"})).unwrap_err().contains("left, right or middle"));
        assert_eq!(scroll_plan(&json!({"x": 5, "y": 5, "direction": "down"})).unwrap().what, "Scrolled down at (5, 5)");
        assert!(scroll_plan(&json!({"x": 5, "y": 5, "direction": "around"})).unwrap_err().contains("up, down, left or right"));
        assert!(scroll_plan(&json!({"x": 5, "y": 5, "direction": "up", "amount": 500})).unwrap_err().contains("1 to 50"));
        write(hearth_ui::time::now() - 3600);
        assert!(click_plan(&json!({"x": 10, "y": 10})).unwrap_err().contains("more than 10 minutes old"));
        // typed text: what is written down is short, and control characters are refused
        assert_eq!(type_text_plan(&json!({"text": "hello"})).unwrap().what, "Typed 5 characters: \u{201c}hello\u{201d}");
        assert!(type_text_plan(&json!({"text": "a\u{1b}[2J"})).unwrap_err().contains("letters, numbers"));
        assert!(type_text_plan(&json!({})).unwrap_err().contains("is missing"));
        assert!(window_do_plan(&json!({"title": "Notes", "do": "explode"})).unwrap_err().contains("front, close"));
        assert_eq!(window_do_plan(&json!({"title": "Notes", "do": "front"})).unwrap().what, "Brought to the front: the window \u{201c}Notes\u{201d}");
    }
}
