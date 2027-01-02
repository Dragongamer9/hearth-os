//! Hearth Calculator: Hearth OS's own calculator. The window is ui/index.html (drawn by WebKitGTK on Linux,
//! WebView2 on Windows); all the arithmetic is in ui/engine.js (decimal numbers, tested by tests/engine.test.js).
//! This side keeps the history, memory and chosen mode (~/.config/hearth-calculator/state.json) and reaches the
//! clipboard.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Hearth's look (Settings › Appearance), shared by Hearth's apps.
#[path = "../../hearth-apptheme/apptheme.rs"]
mod apptheme;
// Safe settings files (atomic, .bak, a damaged file put back instead of starting over).
#[path = "../../hearth-apptheme/appfile.rs"]
mod appfile;
use serde_json::Value;
use std::path::PathBuf;
use tauri::{WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_clipboard_manager::ClipboardExt;

fn state_file() -> PathBuf {
    std::env::var_os("HEARTH_CALCULATOR_CONFIG").map(PathBuf::from)
        .unwrap_or_else(|| dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("hearth-calculator"))
        .join("state.json")
}

static SEEN: appfile::Seen = std::sync::Mutex::new(None);

/// History, memory and mode. A file a power cut damaged is put back from state.json.bak, so the first sum after
/// it can't save an empty history over yours.
#[tauri::command(async)]
fn store_get() -> Value {
    appfile::read_seen(&state_file(), &SEEN).unwrap_or(Value::Null)
}

/// Only what this window changed is merged into the file (atomic, with .bak): a second Calculator window doesn't
/// put back the mode or history the other one just saved.
#[tauri::command(async)]
fn store_set(value: Value) -> Result<(), String> {
    appfile::save_changed(&state_file(), &SEEN, &value).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn clipboard_read(app: tauri::AppHandle) -> String { app.clipboard().read_text().unwrap_or_default() }

#[tauri::command(async)]
fn clipboard_write(app: tauri::AppHandle, text: String) -> Result<(), String> { app.clipboard().write_text(text).map_err(|e| e.to_string()) }

/// WebKit's newer drawing path shows a black window on older Nvidia drivers and on basic graphics (the same rule
/// as Hearth Terminal and the Hearth app).
#[cfg(target_os = "linux")]
fn pick_drawing() {
    const VAR: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    if std::env::var_os(VAR).is_some() { return; }
    let fallback = dirs::config_dir().map(|d| d.join("nimbus").join("drawing-fallback").exists()).unwrap_or(false)
        || std::fs::read_to_string("/proc/cmdline").map(|c| c.split_whitespace().any(|w| w == "nomodeset")).unwrap_or(false);
    let nvidia = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten()
        .any(|e| std::fs::read_to_string(e.path().join("device/vendor")).map(|v| v.trim() == "0x10de").unwrap_or(false));
    // Nvidia: WebKit's newer drawing path (DMA-BUF) crashes these windows on 615.x too, so the older path is used
    // on every Nvidia driver, as Hearth Text, Clock and the other apps already do.
    let _new_driver = std::fs::read_to_string("/sys/module/nvidia/version").unwrap_or_default()
        .trim().split('.').next().and_then(|m| m.parse::<u32>().ok()).map(|m| m >= 560).unwrap_or(false);
    if fallback || nvidia { std::env::set_var(VAR, "1"); }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("hearth-calculator {}", env!("CARGO_PKG_VERSION")); return; }
    if args.iter().any(|a| a == "-h" || a == "--help") { println!("Hearth Calculator\n\nUsage: hearth-calculator [--fullscreen] [--version]"); return; }
    let full = args.iter().any(|a| a == "--fullscreen");
    #[cfg(target_os = "linux")]
    pick_drawing();
    tauri::Builder::default().plugin(apptheme::plugin())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![store_get, store_set, clipboard_read, clipboard_write])
        .setup(move |app| {
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Calculator")
                .inner_size(820.0, 640.0)
                .min_inner_size(340.0, 480.0)
                .fullscreen(full)
                .background_color(apptheme::bg())
                .build()?;
            let _ = w.set_focus();
            Ok(())
        })
        .run(apptheme::named(tauri::generate_context!()))
        .expect("couldn't start Hearth Calculator");
}
