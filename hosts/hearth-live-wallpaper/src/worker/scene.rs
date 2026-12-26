//! Scenes (.pkg): layers, effects, shaders, particles, puppets, text and scripts, drawn by frame-render with Vulkan.
//! Built after frame-rust's own scene runner (crates/tools/src/phase4b.rs, GPL-3.0-only, frame-rust Contributors).
use super::{Meter, Spec, Told, host, tell};
use frame_audio::{SceneSoundPlayer, WasapiLoopbackCapture};
use frame_desktop_host::DesktopHost;
use frame_render::{GpuContext, GpuContextConfig, SceneAlignment, SceneAssetSource, SceneMonitorSurface, SceneQualityConfig, SceneRenderer, ScriptSoundOp};
use serde_json::json;
use std::time::{Duration, Instant};

/// Paused this long, it gives the graphics card's memory back (a game wants it), and loads again when it's seen.
const LET_GO: Duration = Duration::from_secs(20);

struct Drawn { surface: SceneMonitorSurface, renderer: SceneRenderer, gpu: GpuContext }   // dropped in this order
fn load(host: &DesktopHost, spec: &Spec) -> Result<Drawn, String> {
    let cfg = GpuContextConfig::default();
    let w = host.windows().first().ok_or("The screen went away.")?;
    let (x, y) = (w.monitor().bounds.width().max(1), w.monitor().bounds.height().max(1));
    let instance = GpuContext::create_instance(cfg);
    // SAFETY: a Drawn is always dropped before the host drops its window (run() below).
    let s = unsafe { GpuContext::create_surface_for_window(&instance, w) }.map_err(|e| format!("Scenes need a graphics driver with Vulkan: {e}"))?;
    let gpu = GpuContext::new(instance, Some(&s), cfg).map_err(|e| format!("Scenes need a graphics driver with Vulkan: {e}"))?;
    let surface = SceneMonitorSurface::new(&gpu, s, x, y).map_err(|e| e.to_string())?;
    let assets = SceneAssetSource::open(&spec.file, spec.assets.as_deref()).map_err(|e| format!("The scene couldn't be opened: {e}"))?
        .with_user_property_overrides(spec.options.clone().into_iter().collect());
    let q = SceneQualityConfig { alignment: SceneAlignment::parse(&spec.scale), ..SceneQualityConfig::default() };
    let renderer = SceneRenderer::load_for_viewport_with_quality(&gpu, &assets, surface.format(), Some((x, y)), q).map_err(|e| format!("The scene couldn't be loaded: {e}"))?;
    Ok(Drawn { surface, renderer, gpu })
}
fn sound_ops(p: &mut SceneSoundPlayer, ops: Vec<ScriptSoundOp>) {
    for op in ops {
        match op { ScriptSoundOp::Play(n) => p.play(&n), ScriptSoundOp::Stop(n) => p.stop_layer(&n), ScriptSoundOp::Pause(n) => p.pause_layer(&n), ScriptSoundOp::Volume(n, v) => p.set_layer_volume(&n, v) }
    }
}
pub fn run(spec: &Spec, told: &mut Told) -> Result<(), String> {
    let mut host = host(&spec.screen)?;
    let mut scene = Some(load(&host, spec)?);
    let Some(first) = scene.as_mut() else { return Ok(()) };
    let r = first.renderer.report();
    tell(json!({"ev": "loaded", "layers": r.rendered_layers, "effects": r.effects_loaded, "effect_passes": r.effect_passes_compiled, "particles": r.particles_loaded, "puppets": r.puppets_loaded,
        "texts": r.texts_loaded, "scripts": r.scripts_loaded, "sounds": r.sounds_loaded, "own_shaders": r.we_shaders_compiled, "plain_shaders": r.fallback_shaders_used,
        "effects_left_out": r.effects_skipped.iter().take(20).map(|s| crate::library::plain(s, 200)).collect::<Vec<_>>(), "graphics": first.gpu.summary().name}));
    if format!("{:?}", first.gpu.summary().device_type) == "Cpu" { tell(json!({"ev": "note", "text": "This PC's graphics driver has no Vulkan, so the processor draws this scene. It may be slow."})); }
    let hears = first.renderer.uses_audio().then(WasapiLoopbackCapture::start);
    // The scene's sounds are kept aside until sound is on: no sound player, no memory for it, while it's off.
    let mut specs = Some(first.renderer.take_sound_specs()).filter(|s| !s.is_empty());
    let mut sounds: Option<SceneSoundPlayer> = None;
    let every = Duration::from_secs_f64(1.0 / f64::from(spec.fps));
    let (mut next, mut time, mut last, mut ready, mut errors) = (Instant::now(), 0.0f32, None::<Instant>, false, 0u32);
    let (mut meter, mut paused_at) = (Meter::default(), None::<Instant>);
    let r = loop {
        told.now();
        if told.stop { break Ok(()); }
        let ev = host.poll_events(false).map_err(|e| e.to_string())?;
        if ev.quit_requested || host.windows().is_empty() { tell(json!({"ev": "gone"})); break Ok(()); }
        if !ev.topology_diff.is_empty() {
            let b = host.windows()[0].monitor().bounds;
            if !ev.topology_diff.added.is_empty() { drop(scene.take()); } else if let Some(s) = scene.as_mut() { s.surface.resize(&s.gpu, b.width(), b.height()); }
            next = Instant::now();
        }
        if ready && told.paused {
            let since = *paused_at.get_or_insert_with(|| { if let Some(h) = &hears { h.set_paused(true); } if let Some(p) = sounds.as_mut() { p.set_paused(true); } if let Some(s) = &scene { s.gpu.wait_idle(); } Instant::now() });
            if since.elapsed() >= LET_GO && scene.take().is_some() { frame_desktop_host::trim_process_working_set(); }
            last = None;
            told.wait(Duration::from_secs(1));
            continue;
        }
        if paused_at.take().is_some() { if let Some(h) = &hears { h.set_paused(false); } if let Some(p) = sounds.as_mut() { p.set_paused(false); } next = Instant::now(); meter = Meter::default(); }
        if scene.as_ref().is_some_and(|s| s.gpu.is_device_lost()) { scene = None; }
        if scene.is_none() {
            let mut s = load(&host, spec)?;
            let _ = s.renderer.take_sound_specs();
            if let Some(p) = &sounds { s.renderer.adopt_sound_states(&p.layer_states()); }
            time = s.renderer.resume_time(time);
            scene = Some(s);
        }
        let Some(s) = scene.as_mut() else { continue };
        if told.sound && let Some(sp) = specs.take() { let mut p = SceneSoundPlayer::start(sp, f32::from(told.volume) / 100.0, false); sound_ops(&mut p, s.renderer.take_sound_ops()); sounds = Some(p); }
        if let Some(p) = sounds.as_mut() { p.set_master_volume(if told.sound { f32::from(told.volume) / 100.0 } else { 0.0 }); p.tick(); }
        let now = Instant::now();
        if now < next { host.wait_for_frame((next - now).min(Duration::from_millis(50))); continue; }
        next = (next + every).max(now);
        if let Some(l) = last { time += now.duration_since(l).as_secs_f32().min(0.25) * spec.speed; }
        last = Some(now);
        if let Some(h) = &hears { s.renderer.set_audio_spectrum(h.snapshot()); }
        s.renderer.fit_effect_targets(&s.gpu, time);
        let cursor = (spec.mouse && s.renderer.needs_cursor_tracking()).then(|| host.sample_cursor_now().filter(|c| c.monitor_device == spec.screen).map(|c| c.normalized_xy)).flatten();
        if let Some((x, y)) = cursor { s.renderer.dispatch_cursor_move(x, y); }
        s.renderer.follow_cursor(cursor);
        let began = Instant::now();
        match s.surface.render_scene_frame(&s.gpu, &s.renderer, time, cursor) {
            Ok(()) => { errors = 0; meter.drew(began.elapsed()); if !ready { ready = true; tell(json!({"ev": "ready"})); } }
            // A screen that shows nothing right now (covered, just changed) answers late: not a fault by itself.
            Err(e) => { errors += 1; if !ready && errors > 20 { break Err(format!("The scene couldn't be drawn: {e}")); } next = Instant::now() + Duration::from_millis(100); }
        }
        if let Some(p) = sounds.as_mut() { sound_ops(p, s.renderer.take_sound_ops()); }
        meter.beat(|| json!({}));
        // A scene where nothing moves is drawn once.
        while ready && !told.paused && !told.stop && s.renderer.is_strictly_static() && sounds.is_none() {
            told.wait(Duration::from_secs(1));
            let ev = host.poll_events(false).map_err(|e| e.to_string())?;
            if ev.quit_requested || !ev.topology_diff.is_empty() || told.sound { break; }
            meter.beat(|| json!({"fps": 0, "still": true}));
        }
    };
    drop(scene);
    r
}
