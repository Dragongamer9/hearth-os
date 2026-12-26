//! Videos, with libmpv on the screen's own background surface (frame-video), decoded by the graphics card where it can.
use super::{Meter, Spec, Told, host, tell};
use frame_desktop_host::DesktopHost;
use frame_video::{MPV_END_FILE_REASON_ERROR, MpvEventKind, MpvLibrary, VideoPlayer, VideoPlayerConfig, VideoScaleMode};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

const NO_PICTURE: Duration = Duration::from_secs(12);

fn attach(lib: &Arc<MpvLibrary>, host: &DesktopHost, spec: &Spec, told: &Told) -> Result<VideoPlayer, String> {
    let w = host.windows().first().ok_or("The screen went away.")?;
    let b = w.monitor().bounds;
    let c = VideoPlayerConfig { scale_mode: VideoScaleMode::parse(&spec.scale).unwrap_or_default(), muted: !told.sound, volume: f64::from(told.volume), speed: f64::from(spec.speed), ..VideoPlayerConfig::default() };
    let p = VideoPlayer::attach_to_window(lib, w, b.width(), b.height(), c).map_err(|e| format!("The video player couldn't start: {e}"))?;
    p.load_file(&spec.file).map_err(|e| format!("The video couldn't be opened: {e}"))?;
    Ok(p)
}
pub fn run(spec: &Spec, told: &mut Told) -> Result<(), String> {
    let lib = MpvLibrary::load(None).map_err(|e| format!("Playing videos needs the package libmpv2, which this PC doesn't have ({e})."))?;
    let mut host = host(&spec.screen)?;
    let mut player = Some(attach(&lib, &host, spec, told)?);   // always dropped before its window (host)
    let (start, mut ready, mut meter) = (Instant::now(), false, Meter::default());
    let (mut paused, mut heard) = (false, (told.volume, told.sound));
    let r = loop {
        told.now();
        if told.stop { break Ok(()); }
        let ev = host.poll_events(false).map_err(|e| e.to_string())?;
        if ev.quit_requested { tell(json!({"ev": "gone"})); break Ok(()); }
        if !ev.topology_diff.is_empty() {
            let Some(w) = host.windows().first() else { tell(json!({"ev": "gone"})); break Ok(()) };
            if ev.topology_diff.added.is_empty() { if let Some(p) = &player { p.resize(w.monitor().bounds.width(), w.monitor().bounds.height()); } }
            else { drop(player.take()); player = Some(attach(&lib, &host, spec, told)?); paused = false; }
        }
        let Some(p) = player.as_mut() else { break Err("The video player stopped.".into()) };
        let failed = p.drain_events_detailed().iter().any(|e| matches!(e, MpvEventKind::EndFile { reason, .. } if *reason == MPV_END_FILE_REASON_ERROR));
        if failed || (!ready && start.elapsed() > NO_PICTURE) { break Err("This video can't be played. The file is damaged, or in a format this PC can't decode.".into()); }
        if !ready && p.first_frame_presented() { ready = true; tell(json!({"ev": "ready"})); }
        if heard != (told.volume, told.sound) {
            heard = (told.volume, told.sound);
            let _ = p.set_volume(f64::from(told.volume));
            let _ = p.set_muted(!told.sound);
        }
        // Its first picture is shown even when it starts paused, or the screen would stay on the old wallpaper.
        if ready && paused != told.paused { paused = told.paused; p.set_paused(paused).map_err(|e| e.to_string())?; meter = Meter::default(); }
        if paused { told.wait(Duration::from_secs(1)); continue; }
        if ready {
            meter.beat(|| { let s = p.query_stats(); json!({"fps": s.estimated_fps.map(|f| (f * 10.0).round() / 10.0), "dropped": s.dropped_frames,
                "decoder": s.active_hwdec.filter(|h| h != "no" && !h.is_empty()).unwrap_or_else(|| "processor".into()), "size": [s.video_width, s.video_height]}) });
        }
        told.wait(Duration::from_millis(if ready { 250 } else { 20 }));
    };
    drop(player);
    r
}
