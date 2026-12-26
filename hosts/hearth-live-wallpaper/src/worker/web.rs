//! Web wallpapers, in WebKit (frame-web): the page in WebKit's own sandbox, inside this player's box without a network.
//! What Wallpaper Engine gives a page is given too: its options, the frame limit, the sound's spectrum, the pointer.
//! What's playing (title and cover) isn't: that would hand a stranger's page the person's music.
use super::{Meter, Spec, Told, host, tell};
use frame_audio::WasapiLoopbackCapture;
use frame_desktop_host::{EmbeddingMode, WallpaperWindow};
use frame_scene::WallpaperProject;
use frame_web::{LinuxMonitorTarget, WebWallpaperConfig, WebWallpaperView, pump_events_for};
use serde_json::json;
use std::time::{Duration, Instant};

const NO_PICTURE: Duration = Duration::from_secs(20);

fn open(spec: &Spec, w: &WallpaperWindow, layer: bool, project: Option<WallpaperProject>, muted: bool) -> Result<WebWallpaperView, String> {
    let m = w.monitor();
    let logical = |v: i32| (f64::from(v) * 96.0 / f64::from(m.dpi_x.max(48))).round() as i32;
    let to = LinuxMonitorTarget { connector: m.device_name.clone(), logical_origin: (logical(m.bounds.left), logical(m.bounds.top)), layer_shell: layer, private_display: None, interactive: false, allow_web_redirects: false };
    let file = spec.file.strip_prefix(spec.base.canonicalize().unwrap_or_else(|_| spec.base.clone())).map_err(|_| "The page isn't in its own folder.")?;
    WebWallpaperView::build_for_monitor(&to, WebWallpaperConfig {
        root_dir: spec.base.clone(), entry_file: file.to_string_lossy().into_owned(), width: m.bounds.width(), height: m.bounds.height(), target_fps: spec.fps, language: "en-us".into(),
        project, devtools: false, muted, render_scale_percent: 100, high_perf_gpu: false, dpi_scale: m.dpi_x.max(48) as f32 / 96.0, css_filter: None, css_transform: None,
    }).map_err(|e| format!("The web wallpaper couldn't start: {e}"))
}
pub fn run(spec: &Spec, told: &mut Told) -> Result<(), String> {
    let mut host = host(&spec.screen)?;
    let layer = host.embed_target().mode == EmbeddingMode::WlrLayerShell;
    let mut project = WallpaperProject::load_or_infer_from_dir(&spec.base);
    if let Some(p) = project.as_mut() {
        let own = if p.general.properties.is_empty() { &mut p.properties } else { &mut p.general.properties };
        for (k, v) in &spec.options { if let Some(o) = own.get_mut(k) { o.value = v.clone(); } }
    }
    let mut view = open(spec, host.windows().first().ok_or("The screen went away.")?, layer, project.clone(), !told.sound)?;
    let tick = Duration::from_secs_f64(1.0 / f64::from(spec.fps.min(30)));
    let (start, mut ready, mut meter, mut paused) = (Instant::now(), false, Meter::default(), false);
    let (mut hears, mut quiet, mut pointer) = (None::<WasapiLoopbackCapture>, true, None);
    loop {
        told.now();
        if told.stop { return Ok(()); }
        let ev = host.poll_events(false).map_err(|e| e.to_string())?;
        if ev.quit_requested || host.windows().is_empty() { tell(json!({"ev": "gone"})); return Ok(()); }
        let w = &host.windows()[0];
        if !ev.topology_diff.added.is_empty() { view = open(spec, w, layer, project.clone(), !told.sound)?; paused = false; }
        else if !ev.topology_diff.is_empty() { view.set_dpi_scale(w.monitor().dpi_x.max(48) as f32 / 96.0); let _ = view.resize(w.monitor().bounds.width(), w.monitor().bounds.height()); }
        let _ = view.pump_ipc();
        if !ready {
            if view.is_presented() { ready = true; tell(json!({"ev": "ready"})); }
            else if start.elapsed() > NO_PICTURE { return Err("The web wallpaper never showed anything.".into()); }
        }
        view.set_muted(!told.sound);
        if let Some(o) = told.options.take() {
            if let Some(p) = project.as_mut() { let own = if p.general.properties.is_empty() { &mut p.properties } else { &mut p.general.properties }; for (k, v) in &o { if let Some(x) = own.get_mut(k) { x.value = v.clone(); } } }
            // Only the ones that changed are in `o`, as Wallpaper Engine does it.
            let _ = view.apply_user_properties(&o.into_iter().map(|(k, v)| (k, v)).collect());
        }
        if ready && paused != told.paused { paused = told.paused; view.set_paused(paused).map_err(|e| e.to_string())?; if let Some(h) = &hears { h.set_paused(paused); } meter = Meter::default(); }
        if paused { pump_events_for(Duration::from_millis(500)); continue; }
        if hears.is_none() && view.wants_audio() { hears = Some(WasapiLoopbackCapture::start()); }
        if let Some(h) = &hears { let s = h.snapshot(); if !s.is_silent() || !quiet { let _ = view.push_audio_spectrum(&s.to_we_web_128()); quiet = s.is_silent(); } }
        if spec.mouse && let Some(c) = host.sample_cursor_now() && c.monitor_device == spec.screen && pointer != Some(c.local_px) { pointer = Some(c.local_px); let _ = view.forward_mouse_move(c.local_px.0, c.local_px.1); }
        if ready { meter.beat(|| json!({})); }
        pump_events_for(tick);
    }
}
