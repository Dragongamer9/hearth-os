//! Lumen Videos: decodes with ffmpeg (video as raw RGBA frames, audio as PCM
//! played through PipeWire) and presents frames paced by a shared clock.

use std::{
    path::PathBuf,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Ctx, Fonts, KeyEvent, Keysym, Placement, Pointer, Symbol, Weight};

mod pipeline;
mod decoder;
use pipeline::Playback;

const CONTROLS_IDLE: Duration = Duration::from_millis(900);

#[derive(Clone,Copy,Debug)]
struct Controls {x:f32,y:f32,w:f32,h:f32}
fn controls_layout(width:f32,height:f32,stats:bool)->Controls {
    let w=(width-32.0).min(960.0).max(1.0);
    let h=if stats {148.0} else {112.0};
    Controls{x:((width-w)/2.0).floor(),y:(height-h-20.0).max(0.0).floor(),w,h}
}

#[derive(Clone, Default)]
struct Info {
    width: u32,
    height: u32,
    fps: f64,
    duration: f64,
    has_audio: bool,
}

fn probe(path: &PathBuf) -> Result<Info, String> {
    let run = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("ffprobe")
            .args(["-v", "error"])
            .args(args)
            .arg(path)
            .output()
            .map_err(|_| "Lumen Videos needs ffmpeg installed".to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let v = run(&["-select_streams", "v:0", "-show_entries", "stream=width,height,avg_frame_rate", "-of", "csv=p=0"])?;
    let parts: Vec<&str> = v.trim().split(',').collect();
    if parts.len() < 3 {
        return Err("No video stream found".into());
    }
    let fps = match parts[2].split_once('/') {
        Some((a, b)) => a.parse::<f64>().unwrap_or(30.0) / b.parse::<f64>().unwrap_or(1.0).max(1.0),
        None => parts[2].parse().unwrap_or(30.0),
    };
    let d = run(&["-show_entries", "format=duration", "-of", "csv=p=0"])?;
    let a = run(&["-select_streams", "a:0", "-show_entries", "stream=index", "-of", "csv=p=0"])?;
    Ok(Info {
        width: parts[0].parse().unwrap_or(0),
        height: parts[1].parse().unwrap_or(0),
        fps: if fps.is_finite() && fps > 0.0 { fps.min(240.0) } else { 30.0 },
        duration: d.trim().parse().unwrap_or(0.0),
        has_audio: !a.trim().is_empty(),
    })
}

fn fmt_time(t: f64) -> String {
    let t = t.max(0.0) as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}

struct Player {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    path: Option<PathBuf>,
    info: Option<Info>,
    error: Option<String>,
    /// Size of the frame on the GPU picture layer.
    frame_size: Option<(u32, u32)>,
    hide_pending: bool,
    scrub_loading: bool,
    playback: Option<Playback>,
    decoder: decoder::Cache,
    playing: bool,
    /// Media time at `clock_start`.
    position: f64,
    clock_start: Option<Instant>,
    restart_pending: bool,
    restart_revision: u64,
    show_stats: bool,
    last_stats: (u64, u64, u64),
    test_stage: u8,
    test_passed: bool,
    test_frames: u64,
    test_generation: u64,
    test_control_positions: Vec<(Instant, f64)>,
    stats_refresh: Instant,
    /// Shared with the audio thread, as volume × 1000.
    volume: Arc<AtomicU32>,
    muted: bool,
    fullscreen: bool,
    controls_until: Instant,
    seeking: Option<f64>,
    dragging_volume: bool,
    hover: Option<Hit>,
    generation: u64,
    last_click: Option<Instant>,
    opening: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Play,
    Seek(f64),
    Mute,
    Volume(f32),
    Fullscreen,
    Video,
    Open,
}

impl Player {
    fn regression(&mut self, ctx: &mut Ctx<Self>) {
        let stats = self.playback.as_ref().map(|p| {
            let s = p.0.0.lock().unwrap();
            (s.decoded, s.dropped, s.presented)
        }).unwrap_or_default();
        eprintln!("video regression: stage={} position={:.3} playing={} frames={} decoded={} dropped={} sent={} generation={}",
            self.test_stage, self.now(), self.playing, self.test_frames, stats.0, stats.1, stats.2, self.generation);
        self.test_passed &= self.error.is_none();
        match self.test_stage {
            0 => {
                self.test_passed &= self.test_frames > 0 && self.clock_start.is_some();
                let samples = &self.test_control_positions;
                let max_gap = samples.windows(2).map(|pair| pair[1].0.duration_since(pair[0].0)).max().unwrap_or_default();
                self.test_passed &= samples.len() >= 10
                    && samples.last().zip(samples.first()).is_some_and(|(last, first)| last.1 - first.1 > 0.2)
                    && max_gap < Duration::from_millis(200);
                self.test_passed &= self.info.as_ref().is_some_and(|info| self.frame_size == Some((info.width, info.height)));
                eprintln!("video timeline: updates={} max_gap_ms={:.3}", samples.len(), max_gap.as_secs_f64()*1000.0);
                self.set_playing(false, ctx);
                self.test_passed &= self.last_stats.2 == stats.2 && self.last_stats.2 > 0;
                self.test_frames = 0;
            }
            1 => {
                self.test_passed &= self.test_frames == 0 && !self.playing;
                self.seek(3.0, ctx);
            }
            2 => {
                self.test_passed &= self.test_frames == 1 && self.position == 3.0 && !self.playing && self.clock_start.is_none();
                self.test_frames = 0;
                self.seek(2.0, ctx);
                self.seek(4.0, ctx);
                self.seek(6.0, ctx);
            }
            3 => {
                self.test_passed &= self.test_frames == 1 && self.position == 6.0 && !self.playing;
                self.set_playing(true, ctx);
                self.seek(7.0, ctx);
                self.set_playing(false, ctx);
                self.set_playing(true, ctx);
                self.test_generation = self.generation;
            }
            4 => {
                // Frames are counted separately below; generation must not restart on old debounce.
                self.test_passed &= self.playing && self.position == 7.0 && self.generation == self.test_generation;
                self.seek(9.0, ctx);
                self.toggle_stats(ctx);
                self.test_passed &= settings_path().and_then(|p| std::fs::read_to_string(p).ok()) == Some(self.show_stats.to_string());
                if !self.show_stats { self.toggle_stats(ctx); }
            }
            5 => {
                self.test_passed &= self.playing && self.now() >= 9.0 && stats.2 > 0 && self.show_stats;
                self.set_playing(false, ctx);
                self.test_frames = 0;
                self.scrub(2.0, ctx);
            }
            6 => {
                self.test_passed &= self.test_frames == 1 && !self.scrub_loading && self.position == 2.0;
                self.test_frames = 0;
                self.scrub(4.0, ctx);
                self.scrub(5.0, ctx);
                self.scrub(7.0, ctx);
            }
            7 => {
                self.test_passed &= self.test_frames == 2 && self.position == 7.0 && !self.scrub_loading && self.clock_start.is_none();
                let target = self.seeking.take().unwrap_or_default();
                self.seek(target, ctx);
            }
            8 => {
                self.test_passed &= !self.playing && self.position == 7.0 && !self.restart_pending;
                self.seeking=None;
                self.set_playing(true,ctx);
                self.test_generation=self.generation;
                self.stress_controls(0,ctx);
                return;
            }
            _ => unreachable!(),
        }
        self.test_stage += 1;
        ctx.after(Duration::from_millis(900), |p: &mut Player, ctx| p.regression(ctx));
    }

    fn stress_controls(&mut self,index:u32,ctx:&mut Ctx<Self>) {
        if index>=120 {
            self.test_passed &= self.info.as_ref().is_some_and(|info| self.frame_size == Some((info.width, info.height)));
            self.test_passed &= self.generation == self.test_generation;
            eprintln!("video regression: completed passed={}",self.test_passed);
            ctx.close();return;
        }
        if index==40 {self.fullscreen=true;ctx.set_fullscreen(true);}
        if index==80 {self.fullscreen=false;ctx.set_fullscreen(false);}
        let bounds=controls_layout(ctx.width,ctx.height,self.show_stats);
        let x=bounds.x+if index%2==0 {32.0}else{bounds.w-24.0};
        let began=Instant::now();
        self.pointer(Pointer::Motion{x,y:bounds.y+34.0},ctx);
        if began.elapsed()>Duration::from_millis(8) {self.test_passed=false;}
        ctx.after(Duration::from_millis(4),move |player,ctx|player.stress_controls(index+1,ctx));
    }

    fn toggle_stats(&mut self, ctx: &mut Ctx<Self>) {
        self.show_stats = !self.show_stats;
        if let Some(path) = settings_path() {
            let result = std::fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| std::fs::write(&path, self.show_stats.to_string()));
            if let Err(e) = result { eprintln!("Videos settings: {e}"); }
        }
        ctx.redraw();
    }

    fn now(&self) -> f64 {
        if self.playing {
            self.position + self.clock_start.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0)
        } else {
            self.position
        }
    }

    fn cancel(&mut self) {
        if let Some(playback) = &self.playback {
            let stats = playback.0.0.lock().unwrap();
            self.last_stats = (stats.decoded, stats.dropped, stats.presented);
        }
        self.generation = self.generation.wrapping_add(1);
        self.playback = None;
        self.clock_start = None;
    }

    fn start(&mut self, ctx: &mut Ctx<Self>) {
        self.restart_pending = false;
        self.restart_revision = self.restart_revision.wrapping_add(1);
        self.cancel();
        self.last_stats = (0, 0, 0);
        let (Some(path), Some(info)) = (self.path.clone(), self.info.clone()) else { return };
        let generation = self.generation;
        // Preserve source detail for every frame, including the first one.
        // The GPU picture viewport handles window size and fullscreen changes
        // without stretching a reduced decode or restarting playback/audio.
        let (w, h) = (info.width, info.height);
        self.error = None;
        let sender = ctx.sender();
        self.playback = Some(pipeline::start(pipeline::Request {
            decoder: self.decoder.clone(), path, start: self.position, size: (w, h), fps: info.fps,
            preview: !self.playing || self.seeking.is_some(), audio: info.has_audio, volume: self.volume.clone(),
        }, move || sender.send(Box::new(move |p: &mut Player, ctx: &mut Ctx<Player>| {
            if p.generation != generation { return; }
            let Some(playback) = &p.playback else { return };
            let (frame, clock, ended, error) = pipeline::take(&playback.0);
            p.clock_start = if p.playing && p.seeking.is_none() { clock } else { None };
            let received = frame.is_some();
            if let Some(frame) = frame {
                p.scrub_loading = false;
                p.test_frames += 1;
                p.present(frame, w, h, ctx);
            }
            if received && let Some(target) = p.seeking && (target - p.position).abs() > 0.001 {
                p.scrub(target, ctx);
            }
            if ended {
                p.position = p.now().min(p.info.as_ref().map(|i| i.duration).unwrap_or(0.0));
                p.playing = false;
                p.clock_start = None;
                p.error = error;
                p.controls_until = Instant::now() + Duration::from_secs(3600);
                ctx.redraw();
            }
        })).is_ok()));
    }

    fn set_playing(&mut self, play: bool, ctx: &mut Ctx<Self>) {
        if play && self.info.is_none() {self.open_video(ctx);return;}
        if play == self.playing {
            return;
        }
        if play {
            if let Some(info) = &self.info
                && self.position >= info.duration - 0.05
            {
                self.position = 0.0;
            }
            self.playing = true;
            self.start(ctx);
        } else {
            self.position = self.now();
            self.playing = false;
            self.restart_pending = false;
            self.restart_revision = self.restart_revision.wrapping_add(1);
            self.cancel();
        }
        self.show_controls(ctx);
    }

    /// Keep one preview decode in flight. Motion updates the latest target;
    /// accepting a frame starts the next preview if the pointer has moved.
    fn scrub(&mut self, t: f64, ctx: &mut Ctx<Self>) {
        let duration = self.info.as_ref().map_or(0.0, |i| i.duration);
        let target = t.clamp(0.0, (duration - 0.1).max(0.0));
        self.seeking = Some(target);
        if !self.scrub_loading {
            self.scrub_loading = true;
            self.position = target;
            self.start(ctx);
        }
        ctx.redraw();
    }

    fn seek(&mut self, t: f64, ctx: &mut Ctx<Self>) {
        self.scrub_loading = false;
        let dur = self.info.as_ref().map(|i| i.duration).unwrap_or(0.0);
        self.position = t.clamp(0.0, (dur - 0.1).max(0.0));
        self.cancel();
        // Coalesce events in this UI turn without adding a seek delay.
        if !self.restart_pending {
            self.restart_pending = true;
            let revision = self.restart_revision;
            ctx.after(Duration::ZERO, move |p: &mut Player, ctx| {
                if !p.restart_pending || p.restart_revision != revision { return; }
                p.restart_pending = false;
                p.start(ctx);
                ctx.redraw();
            });
        }
        self.show_controls(ctx);
    }

    /// Hands a decoded frame to the compositor independently of the UI clock.
    fn present(&mut self, rgba: Vec<u8>, w: u32, h: u32, ctx: &mut Ctx<Self>) {
        ctx.set_picture(rgba, w, h);
        // Kick off UI frame callbacks when the first frame anchors a new clock,
        // including resume/seek at an unchanged picture size.
        if self.controls_visible() {
            ctx.redraw();
        }
        if self.show_stats && self.stats_refresh.elapsed() >= Duration::from_millis(250) {
            self.stats_refresh = Instant::now();
            ctx.redraw();
        }
        if self.frame_size != Some((w, h)) {
            self.frame_size = Some((w, h));
            self.sync_picture(ctx);
            ctx.redraw();
        }
    }

    /// Where the letterboxed frame goes, in logical pixels.
    fn video_rect(&self, ctx: &Ctx<Self>) -> Option<(i32, i32, i32, i32)> {
        let (fw, fh) = self.frame_size?;
        let (w, h) = (ctx.width as f64, ctx.height as f64);
        let s = (w / fw as f64).min(h / fh as f64);
        let (dw, dh) = ((fw as f64 * s).round() as i32, (fh as f64 * s).round() as i32);
        Some((((w as i32) - dw) / 2, ((h as i32) - dh) / 2, dw.max(1), dh.max(1)))
    }

    fn sync_picture(&self, ctx: &mut Ctx<Self>) {
        let placement = self.frame_size.zip(self.video_rect(ctx)).map(|((fw, fh), dst)| Placement {
            src: (0.0, 0.0, fw as f64, fh as f64),
            dst,
            rotation: 0,
            below: false,
        });
        ctx.place_picture(placement);
    }

    fn set_volume(&mut self, v: f32) {
        self.muted = false;
        self.volume.store((v.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
    }

    fn show_controls(&mut self, ctx: &mut Ctx<Self>) {
        let was_visible = self.controls_visible();
        self.controls_until = Instant::now() + CONTROLS_IDLE;
        self.schedule_hide(ctx);
        if !was_visible {
            ctx.redraw();
        }
    }

    /// One pending timer at a time, re-armed until the controls are due to hide.
    fn schedule_hide(&mut self, ctx: &mut Ctx<Self>) {
        if self.hide_pending {
            return;
        }
        self.hide_pending = true;
        let wait = self.controls_until.saturating_duration_since(Instant::now()) ;
        ctx.after(wait, |p: &mut Player, ctx| {
            p.hide_pending = false;
            if Instant::now() < p.controls_until {
                p.schedule_hide(ctx);
            } else {
                ctx.redraw();
            }
        });
    }

    fn controls_visible(&self) -> bool {
        !self.playing || Instant::now() < self.controls_until || self.seeking.is_some() || self.dragging_volume
    }

    fn open_video(&mut self,ctx:&mut Ctx<Self>) {
        if self.opening {return;}
        self.opening=true;ctx.redraw();let sender=ctx.sender();
        std::thread::spawn(move || {
            let request=serde_json::json!({"title":"Open video","accept_label":"Open","multiple":false,"directory":false,"folder":[],"filters":[["Videos",[[1,"video/*"]]]],"filter":0});
            let result=(||->Result<Option<(PathBuf,Info)>,String>{
                let output=Command::new("lumen-picker").arg("--request").arg(request.to_string()).output().map_err(|e|format!("Could not open file chooser: {e}"))?;
                if !output.status.success() {return Ok(None);}
                let value:serde_json::Value=serde_json::from_slice(&output.stdout).map_err(|e|e.to_string())?;
                let Some(bytes)=value["paths"].as_array().and_then(|paths|paths.first()).and_then(|path|path.as_array()) else{return Ok(None);};
                use std::os::unix::ffi::OsStringExt;
                let bytes:Option<Vec<u8>>=bytes.iter().map(|v|v.as_u64().and_then(|n|u8::try_from(n).ok())).collect();
                let path=PathBuf::from(std::ffi::OsString::from_vec(bytes.ok_or("Invalid filename")?));
                let info=probe(&path)?;Ok(Some((path,info)))
            })();
            let _=sender.send(Box::new(move |player:&mut Player,ctx:&mut Ctx<Player>| {
                player.opening=false;
                match result {
                    Ok(Some((path,info)))=>{
                        player.cancel();player.decoder=decoder::Cache::default();player.path=Some(path);player.info=Some(info);player.error=None;
                        player.position=0.0;player.seeking=None;player.scrub_loading=false;player.playing=true;player.frame_size=None;
                        player.start(ctx);player.show_controls(ctx);ctx.set_title(player.title());
                    },
                    Ok(None)=>{},Err(error)=>player.error=Some(error),
                }
                ctx.redraw();
            }));
        });
    }

    fn tracks(&self,w:f32,h:f32)->((f32,f32,f32),(f32,f32)) {
        let r=controls_layout(w,h,self.show_stats);
        ((r.x+24.0,r.w-48.0,r.y+84.0),(r.x+r.w-180.0,72.0))
    }

    fn hit(&self,x:f32,y:f32,w:f32,h:f32)->Hit {
        if !self.controls_visible() {return Hit::Video;}
        let r=controls_layout(w,h,self.show_stats);
        if x<r.x || x>r.x+r.w || y<r.y || y>r.y+r.h {return Hit::Video;}
        let ((sx,sw,sy),(vx,vw))=self.tracks(w,h);
        if (y-sy).abs()<14.0 && x>=sx-8.0 && x<=sx+sw+8.0 {
            return Hit::Seek((((x-sx)/sw).clamp(0.0,1.0) as f64)*self.info.as_ref().map_or(0.0,|i|i.duration));
        }
        if (y-r.y-34.0).abs()<22.0 {
            if x<r.x+56.0 {return Hit::Play;}
            if (x-(r.x+r.w-24.0)).abs()<18.0 {return Hit::Open;}
            if (x-(r.x+r.w-64.0)).abs()<18.0 {return Hit::Fullscreen;}
            if x>=vx-44.0 && x<vx-8.0 {return Hit::Mute;}
            if x>=vx-8.0 && x<=vx+vw+8.0 {return Hit::Volume(((x-vx)/vw).clamp(0.0,1.0));}
        }
        Hit::Video
    }

}

impl App for Player {
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn app_id(&self) -> &'static str {
        "lumen-videos"
    }

    fn title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| format!("{} — Videos", n.to_string_lossy()))
            .unwrap_or_else(|| "Videos".into())
    }

    fn initial_size(&self) -> (u32, u32) {
        let Some(info) = &self.info else { return (960, 540) };
        // Open at the video's aspect, within a sensible size.
        let w = info.width.clamp(480, 1280);
        let h = (w as f64 * info.height as f64 / info.width.max(1) as f64) as u32;
        (w, h.max(270))
    }

    fn resized(&mut self, ctx: &mut Ctx<Self>) {
        self.sync_picture(ctx);
    }

    fn frame(&mut self, ctx: &mut Ctx<Self>) {
        if self.playing && self.clock_start.is_some() && self.controls_visible() && self.seeking.is_none() {
            ctx.redraw();
        }
    }

    fn started(&mut self, ctx: &mut Ctx<Self>) {
        if let Some(path)=self.path.clone() {
            self.opening=true;
            let sender=ctx.sender();
            std::thread::spawn(move || {
                let result=probe(&path);
                let _=sender.send(Box::new(move |player:&mut Player,ctx:&mut Ctx<Player>| {
                    player.opening=false;
                    match result {
                        Ok(info)=>{player.info=Some(info);player.set_playing(true,ctx);},
                        Err(error)=>player.error=Some(error),
                    }
                    ctx.redraw();
                }));
            });
        }
        if std::env::var_os("LUMEN_TEST_VIDEO").is_some() {
            if private_test_environment() {
                ctx.after(Duration::from_secs(1), |p: &mut Player, ctx| p.regression(ctx));
            } else {
                eprintln!("video regression: refused non-private XDG environment");
                ctx.close();
            }
        }
    }

    fn min_size(&self)->(u32,u32) {(560,360)}

    fn controls_region(&self,ctx:&Ctx<Self>)->Option<(i32,i32,u32,u32)> {
        let r=controls_layout(ctx.width,ctx.height,self.show_stats);
        Some((r.x as i32,r.y as i32,r.w as u32,r.h as u32))
    }

    fn controls_visible(&self,_ctx:&Ctx<Self>)->bool {
        self.controls_visible()
    }

    fn draw(&mut self,c:&mut Canvas,ctx:&Ctx<Self>) {
        if !self.controls_visible() {return;}
        let p=&self.palette;let f=&self.fonts;
        let (w,h)=(c.width,c.height);
        c.rounded_rect(0.0,0.0,w,h,8.0,p.surface_container_high);
        c.rounded_rect_outline(0.5,0.5,w-1.0,h-1.0,8.0,1.0,p.outline_variant.with_alpha(0.6));
        let (accent,on_accent)=p.accent_fill();
        c.circle(32.0,34.0,20.0,if self.hover==Some(Hit::Play){accent.layer(on_accent,0.12)}else{accent});
        if self.playing {
            c.rounded_rect(25.0,26.0,5.0,16.0,1.5,on_accent);c.rounded_rect(34.0,26.0,5.0,16.0,1.5,on_accent);
        } else {c.symbol(Symbol::Play,33.0,34.0,22.0,on_accent);}
        let duration=self.info.as_ref().map_or(0.0,|i|i.duration);
        let now=self.seeking.unwrap_or_else(||self.now()).clamp(0.0,duration.max(0.0));
        if self.test_stage == 0 && self.playing && self.clock_start.is_some() && std::env::var_os("LUMEN_TEST_VIDEO").is_some() {
            self.test_control_positions.push((Instant::now(), now));
        }
        let time=format!("{} / {}",fmt_time(now),fmt_time(duration));
        c.text(f,&time,68.0,25.0,13.0,Weight::Medium,Align::Start,p.on_surface);
        let title=if self.opening {"Opening…".into()}else if let Some(error)=&self.error {error.clone()}else{self.path.as_ref().and_then(|p|p.file_name()).map(|p|p.to_string_lossy().into_owned()).unwrap_or_else(||"Open a video".into())};
        let title=Canvas::ellipsize(f,&title,11.0,Weight::Regular,(w-338.0).max(40.0));
        c.text(f,&title,68.0,45.0,11.0,Weight::Regular,Align::Start,if self.error.is_some(){p.error}else{p.on_surface_variant});
        for (x,hit,symbol) in [(w-206.0,Hit::Mute,if self.muted{Symbol::VolumeMute}else{Symbol::VolumeLevel(2)}),(w-64.0,Hit::Fullscreen,if self.fullscreen{Symbol::Restore}else{Symbol::Maximize}),(w-24.0,Hit::Open,Symbol::Folder)] {
            if self.hover==Some(hit) {c.circle(x,34.0,17.0,p.secondary_container.with_alpha(0.3));}
            c.symbol(symbol,x,34.0,18.0,p.on_surface);
        }
        let volume=if self.muted{0.0}else{self.volume.load(Ordering::Relaxed) as f32/1000.0};
        c.control_slider(w-180.0,34.0,72.0,volume,p.controls(),!self.muted);
        let fraction=if duration>0.0{(now/duration) as f32}else{0.0};
        c.control_slider(24.0,84.0,w-48.0,fraction,p.controls(),duration>0.0);
        if self.show_stats {
            let (decoded,dropped,presented)=self.playback.as_ref().map(|p|{let s=p.0.0.lock().unwrap();(s.decoded,s.dropped,s.presented)}).unwrap_or(self.last_stats);
            c.text(f,&format!("Decoded {decoded} · skipped {dropped} · delivered {presented}"),24.0,126.0,11.0,Weight::Regular,Align::Start,p.on_surface_variant);
        }
        let _=ctx;
    }

    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        let vol = self.volume.load(Ordering::Relaxed) as f32 / 1000.0;
        match e.keysym {
            Keysym::o | Keysym::O if ctx.modifiers.ctrl => self.open_video(ctx),
            Keysym::space | Keysym::k => {
                let play = !self.playing;
                self.set_playing(play, ctx);
            }
            Keysym::Right | Keysym::l => {
                let t = self.now() + 5.0;
                self.seek(t, ctx);
            }
            Keysym::Left | Keysym::j => {
                let t = self.now() - 5.0;
                self.seek(t, ctx);
            }
            Keysym::Up => {
                self.set_volume(vol + 0.05);
                self.show_controls(ctx);
            }
            Keysym::Down => {
                self.set_volume(vol - 0.05);
                self.show_controls(ctx);
            }
            Keysym::d => self.toggle_stats(ctx),
            Keysym::m => {
                self.muted = !self.muted;
                if self.muted {
                    self.volume.store(0, Ordering::Relaxed);
                } else if vol == 0.0 {
                    self.set_volume(1.0);
                }
                self.show_controls(ctx);
            }
            Keysym::f | Keysym::F11 => {
                self.fullscreen = !self.fullscreen;
                ctx.set_fullscreen(self.fullscreen);
            }
            Keysym::Escape => {
                if self.fullscreen {
                    self.fullscreen = false;
                    ctx.set_fullscreen(false);
                } else {
                    ctx.close();
                }
            }
            _ => {}
        }
        ctx.redraw();
    }

    fn pointer(&mut self, ev: Pointer, ctx: &mut Ctx<Self>) {
        let (w, h) = (ctx.width, ctx.height);
        let before = (self.hover, self.seeking.is_some(), self.dragging_volume);
        let moving = matches!(ev, Pointer::Motion { .. });
        match ev {
            Pointer::Motion { x, y } => {
                self.show_controls(ctx);
                let hit = self.hit(x, y, w, h);
                if self.seeking.is_some() {
                    let ((sx, sw, _), _) = self.tracks(w, h);
                    let dur = self.info.as_ref().map(|i| i.duration).unwrap_or(0.0);
                    self.scrub((((x - sx) / sw).clamp(0.0, 1.0) as f64) * dur, ctx);
                }
                if self.dragging_volume {
                    let (_, (vx, vw)) = self.tracks(w, h);
                    self.set_volume((x - vx) / vw);
                }
                self.hover = Some(hit);
            }
            Pointer::Press { x, y, button: BTN_LEFT } => match self.hit(x, y, w, h) {
                Hit::Open => self.open_video(ctx),
                Hit::Play => {
                    let play = !self.playing;
                    self.set_playing(play, ctx);
                }
                Hit::Seek(t) => self.scrub(t, ctx),
                Hit::Mute => {
                    self.muted = !self.muted;
                    if self.muted {
                        self.volume.store(0, Ordering::Relaxed);
                    } else {
                        self.set_volume(1.0);
                    }
                }
                Hit::Volume(v) => {
                    self.dragging_volume = true;
                    self.set_volume(v);
                }
                Hit::Fullscreen => {
                    self.fullscreen = !self.fullscreen;
                    ctx.set_fullscreen(self.fullscreen);
                }
                Hit::Video => {
                    let now = Instant::now();
                    if self.last_click.is_some_and(|t| now.duration_since(t).as_millis() < 400) {
                        // Double click toggles fullscreen; undo the single-click pause.
                        self.last_click = None;
                        self.fullscreen = !self.fullscreen;
                        ctx.set_fullscreen(self.fullscreen);
                        let play = !self.playing;
                        self.set_playing(play, ctx);
                    } else {
                        self.last_click = Some(now);
                        let play = !self.playing;
                        self.set_playing(play, ctx);
                    }
                }
            },
            Pointer::Release { .. } => {
                if let Some(t) = self.seeking.take() {
                    self.seek(t, ctx);
                }
                self.dragging_volume = false;
            }
            Pointer::Scroll { dy, discrete, .. } => {
                let vol = self.volume.load(Ordering::Relaxed) as f32 / 1000.0;
                let steps = if discrete != 0 { discrete as f32 } else { dy / 15.0 };
                self.set_volume(vol - steps * 0.05);
                self.show_controls(ctx);
            }
            Pointer::Leave => self.hover = None,
            _ => {}
        }
        // Plain mouse movement over the video costs nothing.
        if !moving || before != (self.hover, self.seeking.is_some(), self.dragging_volume) || self.seeking.is_some() || self.dragging_volume {
            ctx.redraw();
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("lumen-videos/show-dropped-frames"))
}

fn private_test_environment() -> bool {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else { return false };
    let Some(root) = runtime.parent() else { return false };
    root.parent() == Some(std::path::Path::new("/tmp"))
        && root.file_name().is_some_and(|n| n.to_string_lossy().starts_with("lumen-test-"))
        && ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME"]
            .iter().all(|key| std::env::var_os(key).map(PathBuf::from).is_some_and(|p| p.parent() == Some(root)))
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| {
            use std::os::unix::fs::FileTypeExt;
            let display = PathBuf::from(v);
            let socket = if display.is_absolute() { display } else { runtime.join(display) };
            socket.parent() == Some(runtime.as_path())
                && std::fs::symlink_metadata(socket).is_ok_and(|m| m.file_type().is_socket())
        })
}

fn main() {
    if std::env::var_os("LUMEN_TEST_VIDEO").is_some() && !private_test_environment() {
        eprintln!("video regression: refused non-private XDG environment");
        return;
    }
    let path = std::env::args().nth(1).map(|a| PathBuf::from(a.strip_prefix("file://").unwrap_or(&a).to_string()));
    let (info,error)=(None,None);
    lumen_app::run(Player {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        path,
        info,
        error,
        frame_size: None,
        hide_pending: false,
        scrub_loading: false,
        playback: None,
        decoder: decoder::Cache::default(),
        playing: false,
        position: 0.0,
        clock_start: None,
        restart_pending: false,
        restart_revision: 0,
        show_stats: settings_path().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|s| s.trim() == "true"),
        last_stats: (0, 0, 0),
        test_stage: 0,
        test_passed: true,
        test_frames: 0,
        test_generation: 0,
        test_control_positions: Vec::new(),
        stats_refresh: Instant::now(),
        volume: Arc::new(AtomicU32::new(
            std::env::var("LUMEN_VIDEOS_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()).map(|v| (v.clamp(0.0, 1.0) * 1000.0) as u32).unwrap_or(1000),
        )),
        muted: false,
        fullscreen: false,
        controls_until: Instant::now(),
        seeking: None,
        dragging_volume: false,
        hover: None,
        generation: 0,
        last_click: None,
        opening: false,
    });
    pipeline::drain();
}

#[cfg(test)]
mod overlay_tests {
    use super::*;
    #[test]
    fn controls_stay_small_and_inside_the_window_at_all_sizes() {
        for (w,h) in [(560.0,360.0),(1280.0,720.0),(3840.0,2160.0)] {
            let r=controls_layout(w,h,false);
            assert!(r.x>=0.0&&r.y>=0.0&&r.x+r.w<=w&&r.y+r.h<=h);
            assert!(r.w<=960.0&&r.h==112.0);
            if w>=1280.0 {assert!(r.w*r.h<w*h/5.0);}
        }
    }
}
