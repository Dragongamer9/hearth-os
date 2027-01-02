//! Hearth's look in Hearth's own apps (the Tauri ones: Paint, Photos, Text, Terminal, Disks, Tools...).
//!
//! Mantel's Settings › Appearance picks a look (Steam-style or Hearth), dark or light, and an accent;
//! hosts/linux/desktop/theme/hearth-theme writes it for apps to ~/.config/hearth/theme.css as CSS variables with
//! the names the apps' own style sheets use (--bg, --bg2, --panel, --panel2, --panel3, --line, --text, --muted,
//! --faint, --danger, --ember / --accent / --focus, --flame, --ink, --glow, --r, --corner, --font) and the same
//! tokens to theme.json. This file puts that CSS in every window of the app before its page shows, and follows
//! the file while the app is open, so a new look reaches open apps within a couple of seconds.
//!
//! Each app includes this one file (no crate, so no Cargo.lock changes):
//!     #[path = "../../hearth-apptheme/apptheme.rs"] mod apptheme;
//!     tauri::Builder::default().plugin(apptheme::plugin()) ...
//!     WebviewWindowBuilder::new(...).background_color(apptheme::bg())
//!
//! In the page: `window.hearthTheme` holds the tokens ({bg: "#171a21", ..., scheme: "dark"}) and a `hearth-theme`
//! event fires on window when they change (for colours an app draws itself, on a canvas or in a terminal).
//! The app's own :root colours stay as the fallback (Ember on Windows has no theme file). Without the file on
//! Linux (hearth-theme hasn't run yet) the default look, Steam-style dark, is used.
//!
//! Size: in a desktop window (Desktop Mode, or any desktop that isn't gamescope) desktop.css is added after the
//! look, so the apps' text is the size of Mantel's bar instead of growing with the window's width (their style
//! sheets are made big for Game Mode and TVs). Game Mode (gamescope, `--fullscreen`) keeps the big sizes.
//! `HEARTH_APP_SIZE=desktop|big` overrides the guess (tests, and anyone who wants the big sizes on a desktop).
#![allow(dead_code)]

// Edit layout (Blocks) in every one of these apps: edit.js in the page, what it keeps, Describe it.
#[path = "editlayout.rs"]
mod editlayout;

// What the app tells the one log (Hearth from scratch, os-bases/scratch/LOGS.md); shared with hearth-ui's apps.
#[path = "onelog.rs"]
pub mod onelog;

// The name people read: Hearth, or Brackhorn where the app runs on that (shared with hearth-ui's apps).
#[path = "words.rs"]
pub mod words;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::webview::PageLoadEvent;
use tauri::{Manager, Runtime};

/// Steam-style dark, Mantel's default look: `hearth-theme --app-css steam dark` (test_apps_theme.py checks it).
const DEFAULT_CSS: &str = r##"/* Written by hearth-theme (steam, dark, accent #1a9fff): the look for Hearth's apps. */
:root:root{color-scheme:dark;--bg:#171a21;--bg2:#1b2838;--panel:#1e2633;--panel2:#24303f;--panel3:#2a475e;--line:#32404f;--text:#dce5ed;--muted:#8f98a0;--faint:#646b72;--danger:#e5484d;--ember:#1a9fff;--accent:#1a9fff;--flame:#66c0f4;--ink:#06121d;--focus:#1a9fff;--glow:#172737;--chrome:#1b2838;--accentInk:#06121d;--r:4px;--corner:4px;--font:"Inter", system-ui, "Segoe UI", Cantarell, "Noto Sans", sans-serif}
"##;

/// Desktop Mode's size for the apps (the bar's text size; see desktop.css).
const DESKTOP_CSS: &str = include_str!("desktop.css");

/// Is this app in a desktop window? Not in gamescope (Steam Game Mode and Hearth's own Game Mode), not opened
/// `--fullscreen` (how Game Mode opens Hearth's apps), not in Steam's Big Picture, and only on Linux (Ember on
/// Windows is a gamepad shell). `HEARTH_APP_SIZE=desktop` or `big` decides it instead.
pub fn desktop_size() -> bool {
    desktop_size_for(
        cfg!(target_os = "linux"),
        std::env::var("HEARTH_APP_SIZE").ok().as_deref(),
        std::env::args().skip(1).any(|a| a == "--fullscreen"),
        // Desktop Mode first (labwc or, 1.14, KWin: as nimbus-mode decides), in case gamescope's variables were left behind.
        std::env::var_os("LABWC_PID").is_none()
            && std::env::var_os("HEARTH_DESKTOP_PID").is_none()
            && (std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
                || std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_ascii_lowercase().contains("gamescope")).unwrap_or(false)
                || std::env::var("SteamGamepadUI").map(|v| v == "1").unwrap_or(false)),
    )
}

fn desktop_size_for(linux: bool, forced: Option<&str>, fullscreen: bool, gamescope: bool) -> bool {
    match forced {
        Some("desktop") => return true,
        Some("big") => return false,
        _ => {}
    }
    linux && !fullscreen && !gamescope
}

/// What goes in the page: the look, and Desktop Mode's size when on a desktop.
pub fn page_css() -> String {
    let mut c = css();
    if desktop_size() {
        c.push('\n');
        c.push_str(DESKTOP_CSS);
    }
    c
}

/// ~/.config/hearth/theme.css ($HEARTH_THEME_CSS for tests).
pub fn css_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HEARTH_THEME_CSS") {
        return Some(PathBuf::from(p));
    }
    let conf = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(conf.join("hearth").join("theme.css"))
}

/// The CSS for the chosen look.
pub fn css() -> String {
    match css_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        Some(s) if s.contains("--bg:") => s,
        _ if cfg!(target_os = "linux") => DEFAULT_CSS.to_string(),
        _ => String::new(),
    }
}

/// A token's value from the CSS (`token("bg")` -> "#171a21").
pub fn token(name: &str) -> Option<String> {
    let css = css();
    let key = format!("--{}:", name);
    let at = css.find(&key)? + key.len();
    let rest = &css[at..];
    let end = rest.find(|c| c == ';' || c == '}').unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

/// The window's background before the page draws: the look's --bg (Hearth's dark brown without one).
pub fn bg() -> tauri::window::Color {
    let parse = |h: &str| -> Option<(u8, u8, u8)> {
        let h = h.strip_prefix('#')?;
        if h.len() != 6 {
            return None;
        }
        let n = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        Some((n(0)?, n(2)?, n(4)?))
    };
    let (r, g, b) = token("bg").as_deref().and_then(parse).unwrap_or((15, 11, 9));
    tauri::window::Color(r, g, b, 255)
}

/// `s` as a JavaScript string literal.
fn js_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '<' => o.push_str("\\u003c"),
            '\u{2028}' => o.push_str("\\u2028"),
            '\u{2029}' => o.push_str("\\u2029"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Runs before each page's own scripts: a <style id="hearth-theme"> with the CSS (its `:root:root` outranks the
/// app's own `:root`), window.hearthTheme, and window.__hearthTheme(css) for later changes.
fn script(css: &str) -> String {
    format!(
        r#"(function(){{
  if (window.__hearthTheme) return;
  var css = {css};
  function tokens(c) {{
    var t = {{}}, re = /--([\w-]+)\s*:\s*([^;}}]+)/g, m;
    while ((m = re.exec(c))) t[m[1]] = m[2].trim();
    var s = /color-scheme\s*:\s*(\w+)/.exec(c);
    t.scheme = s ? s[1] : 'dark';
    return t;
  }}
  function put() {{
    var d = document, root = d.documentElement;
    if (!root) return false;
    var s = d.getElementById('hearth-theme');
    if (!s) {{ s = d.createElement('style'); s.id = 'hearth-theme'; (d.head || root).appendChild(s); }}
    if (s.textContent !== css) s.textContent = css;
    root.classList.toggle('hearth-light', window.hearthTheme.scheme === 'light');
    return true;
  }}
  window.hearthTheme = tokens(css);
  window.__hearthTheme = function(c) {{
    if (typeof c !== 'string' || !c) return;
    var changed = c !== css;
    css = c; window.hearthTheme = tokens(c); put();
    if (changed) try {{ window.dispatchEvent(new CustomEvent('hearth-theme', {{ detail: window.hearthTheme }})); }} catch (e) {{}}
  }};
  if (!put()) {{
    var o = new MutationObserver(function() {{ if (put()) o.disconnect(); }});
    o.observe(document, {{ childList: true, subtree: true }});
  }}
  document.addEventListener('DOMContentLoaded', put);
}})();"#,
        css = js_str(css)
    )
}

fn apply_js(css: &str) -> String {
    format!("window.__hearthTheme && window.__hearthTheme({});", js_str(css))
}

fn stamp() -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(css_path()?).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Checks the file's time every 1.5 s (a stat, nothing more) and gives every window the new look.
fn watch<R: Runtime>(app: tauri::AppHandle<R>) {
    let mut last = stamp();
    loop {
        std::thread::sleep(Duration::from_millis(1500));
        let now = stamp();
        if now != last {
            last = now;
            let js = apply_js(&page_css());
            for w in app.webview_windows().values() {
                let _ = w.eval(js.as_str());
            }
        }
    }
}

/// Edit layout's page part, for an app that puts its own scripts in its own page (Trivet), with [`edit_plugin`].
pub fn edit_script() -> String {
    editlayout::script()
}
/// Only Edit layout's answers (what's kept, Describe it): the plugin of an app that uses [`edit_script`].
pub fn edit_plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("hearth-editlayout").register_asynchronous_uri_scheme_protocol("hearthedit", |_ctx, req, responder| edit_answer(req, responder)).build()
}
fn edit_answer(req: tauri::http::Request<Vec<u8>>, responder: tauri::UriSchemeResponder) {
    let (path, query) = (req.uri().path().to_string(), req.uri().query().unwrap_or("").to_string());
    // (its own thread: Describe it may ask an AI, and the window stays live)
    std::thread::spawn(move || {
        let made = tauri::http::Response::builder()
            .header("Content-Type", "application/json")
            .header("Access-Control-Allow-Origin", if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" })
            .header("Cache-Control", "no-store")
            .body(if path.trim_matches('/') == "log" { told(&query) } else { editlayout::answer(&path, &query).to_string().into_bytes() });
        if let Ok(r) = made {
            responder.respond(r);
        }
    });
}

/// What onelog.js says happened in the page.
fn told(query: &str) -> Vec<u8> {
    let v = editlayout::asked(query);
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    match v["k"].as_str() {
        Some("press") => onelog::pressed(v["t"].as_array().into_iter().flatten().filter_map(|t| Some(t.as_str()?.to_string())).collect(), ""),
        Some("change") => onelog::changed(s("t"), s("v")),
        // (a command's name is the app's own; anything else there is not one)
        Some("ask") if s("t").chars().all(|c| c.is_ascii_alphanumeric() || "_:|-".contains(c)) => onelog::asked(s("t"), None, s("e"), v["d"].as_u64().unwrap_or(0)),
        Some("says") => onelog::shown(&s("t"), ["can't", "couldn't", "didn't", "isn't", "fail", "error", "wrong", "not "].iter().any(|w| s("t").to_lowercase().contains(w))),
        Some("broke") => onelog::asked("the app's page".into(), None, s("t"), 0),
        _ => {}
    }
    b"{}".to_vec()
}

/// The page's part, only in the app's own pages (never in a site an app shows).
fn log_script() -> String {
    if !onelog::on() {
        return String::new();
    }
    format!("(function(){{ if (!/^(tauri|file):$/.test(location.protocol) && location.hostname !== 'tauri.localhost') return;\n{}\n}})();", include_str!("onelog.js"))
}

/// The app's pages as they were made: whose words stand on a button is looked up in them.
fn own_pages<R: Runtime>(app: &tauri::AppHandle<R>) {
    let app = app.clone();
    onelog::pages(move || {
        let r = app.asset_resolver();
        let names: Vec<String> = r.iter().map(|(n, _)| n.to_string()).filter(|n| [".html", ".js", ".mjs", ".json"].iter().any(|e| n.ends_with(e))).collect();
        names.into_iter().filter_map(|n| r.get(n)).map(|a| a.bytes).collect()
    });
}

/// The app's own pages, with the name of the system it runs on put in as they're asked for.
struct Said<R: Runtime>(Box<dyn tauri::Assets<R>>);

impl<R: Runtime> tauri::Assets<R> for Said<R> {
    fn setup(&self, app: &tauri::App<R>) {
        self.0.setup(app)
    }
    fn get(&self, key: &tauri::utils::assets::AssetKey) -> Option<std::borrow::Cow<'_, [u8]>> {
        let b = self.0.get(key)?;
        let n: &str = key.as_ref();
        if ![".html", ".js", ".mjs"].iter().any(|e| n.ends_with(e)) {
            return Some(b);
        }
        match std::str::from_utf8(&b) {
            Ok(t) => Some(words::page(t).into_bytes().into()),
            _ => Some(b),
        }
    }
    fn iter(&self) -> Box<tauri::utils::assets::AssetsIter<'_>> {
        self.0.iter()
    }
    fn csp_hashes(&self, page: &tauri::utils::assets::AssetKey) -> Box<dyn Iterator<Item = tauri::utils::assets::CspHash<'_>> + '_> {
        self.0.csp_hashes(page)
    }
}

/// Nothing, for the moment the pages change hands.
struct Gone;

impl<R: Runtime> tauri::Assets<R> for Gone {
    fn get(&self, _: &tauri::utils::assets::AssetKey) -> Option<std::borrow::Cow<'_, [u8]>> {
        None
    }
    fn iter(&self) -> Box<tauri::utils::assets::AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }
    fn csp_hashes(&self, _: &tauri::utils::assets::AssetKey) -> Box<dyn Iterator<Item = tauri::utils::assets::CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

/// Round what every app starts from: `.run(apptheme::named(tauri::generate_context!()))`. On Hearth OS it's handed back as it is.
pub fn named<R: Runtime>(mut ctx: tauri::Context<R>) -> tauri::Context<R> {
    if words::here() {
        let own = ctx.set_assets(Box::new(Gone));
        ctx.set_assets(Box::new(Said(own)));
        for w in &mut ctx.config_mut().app.windows {
            w.title = words::word(&w.title).into_owned();
        }
    }
    ctx
}

/// The plugin: the look in every page, and changes followed while the app is open.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    onelog::begin(&editlayout::app_id());
    Builder::new("hearth-apptheme")
        .js_init_script(format!("{}\n{}\n{}", script(&page_css()), editlayout::script(), log_script()))
        .on_event(|_app, e| {
            if matches!(e, tauri::RunEvent::Exit) {
                onelog::end("");
            }
        })
        .register_asynchronous_uri_scheme_protocol("hearthedit", |_ctx, req, responder| edit_answer(req, responder))
        .on_window_ready(|w| {
            // (a window the app opens by its own words; a document's name comes later)
            if let Ok(t) = w.title() {
                if let std::borrow::Cow::Owned(new) = words::word(&t) {
                    if new != t { let _ = w.set_title(&new); }
                }
            }
        })
        .on_page_load(|webview, payload| {
            // A page opened after the look changed (the script above carries the look from the app's start).
            if matches!(payload.event(), PageLoadEvent::Finished) {
                let _ = webview.eval(apply_js(&page_css()).as_str());
            }
        })
        .setup(|app, _api| {
            own_pages(app);
            let app = app.clone();
            std::thread::spawn(move || watch(app));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod size_tests {
    use super::desktop_size_for;

    #[test]
    fn desktop_window_gets_the_bars_size_game_mode_stays_big() {
        assert!(desktop_size_for(true, None, false, false));          // Desktop Mode (labwc), GNOME, KDE
        assert!(!desktop_size_for(true, None, true, false));          // opened --fullscreen from Game Mode
        assert!(!desktop_size_for(true, None, false, true));          // in gamescope
        assert!(!desktop_size_for(false, None, false, false));        // Ember on Windows
        assert!(desktop_size_for(true, Some("desktop"), true, true));
        assert!(!desktop_size_for(true, Some("big"), false, false));
    }
}
