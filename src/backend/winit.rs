//! Nested backend: runs Lumen as a window inside another compositor, for testing.

use std::time::Duration;

use smithay::{
    backend::{
        renderer::{ImportDma, ImportMemWl, damage::OutputDamageTracker, element::RenderElementStates, gles::GlesRenderer},
        egl::EGLDevice,
        winit::{self, WinitEvent, WinitGraphicsBackend},
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::{EventLoop, LoopSignal},
        wayland_server::Display,
    },
    utils::Transform,
    wayland::dmabuf::DmabufFeedbackBuilder,
};
use tracing::warn;

use super::Backend;
use crate::{
    config::Config,
    state::{Lumen, OutputState},
};

pub struct WinitData {
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    pub output: Option<Output>,
    damage_tracker: Option<OutputDamageTracker>,
    last_states: RenderElementStates,
    pub redraw_needed: bool,
}

pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<Lumen> = EventLoop::try_new()?;
    let display: Display<Lumen> = Display::new()?;
    let (backend, winit_loop) = winit::init::<GlesRenderer>()?;
    if let Ok(title) = std::env::var("LUMEN_DEV_TITLE") { backend.window().set_title(&title); }
    let signal: LoopSignal = event_loop.get_signal();

    let data = WinitData {
        backend,
        output: None,
        damage_tracker: None,
        last_states: RenderElementStates::default(),
        redraw_needed: true,
    };
    let mut state = Lumen::new(display, event_loop.handle(), signal, Backend::Winit(data), config);

    let (size, scale_factor) = match &state.backend {
        Backend::Winit(w) => (w.backend.window_size(), w.backend.scale_factor()),
        _ => unreachable!(),
    };
    let refresh = match &state.backend { Backend::Winit(w) => nested_refresh(&w.backend), _ => 60_000 };
    let mode = Mode {
        size,
        refresh,
    };
    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Lumen".into(),
            model: "Nested".into(),
            serial_number: "0".into(),
        },
    );
    output.user_data().insert_if_missing(|| OutputState::new("winit", &state.config));
    let _global = output.create_global::<Lumen>(&state.display_handle);
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        Some(Scale::Fractional(scale_factor)),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    for space in &mut state.workspaces {
        space.map_output(&output, (0, 0));
    }
    state.outputs.push(output.clone());

    if let Backend::Winit(w) = &mut state.backend {
        w.damage_tracker = Some(OutputDamageTracker::from_output(&output));
        w.output = Some(output.clone());
        let formats = w.backend.renderer().dmabuf_formats();
        if let Ok(feedback) = DmabufFeedbackBuilder::new(render_dev_id(w.backend.renderer()), formats).build() {
            let global = state
                .dmabuf_state
                .create_global_with_default_feedback::<Lumen>(&state.display_handle, &feedback);
            state.dmabuf_global = Some(global);
        } else {
            warn!("no dmabuf feedback; clients fall back to shm");
        }
        let shm = w.backend.renderer().shm_formats();
        state.shm_state.update_formats(shm);
    }

    crate::startup(&mut state);
    let synthetic_input = std::env::var_os("LUMEN_TEST_X11_WINDOWS").is_some()
        || std::env::var_os("LUMEN_TEST_VIDEO").is_some()
        || std::env::var_os("LUMEN_TEST_KEYBOARD").is_some()
        || std::env::var_os("LUMEN_TEST_WALLPAPER").is_some()
        || std::env::var_os("LUMEN_TEST_ANIM").is_some()
        || std::env::var_os("LUMEN_TEST_RESIZE").is_some()
        || std::env::var_os("LUMEN_TEST_LAYOUT").is_some()
        || std::env::var_os("LUMEN_TEST_SNAP").is_some()
        || std::env::var_os("LUMEN_TEST_CURSOR").is_some()
        || std::env::var_os("LUMEN_TEST_CAPTURE_DIR").is_some();

    event_loop
        .handle()
        .insert_source(winit_loop, move |event, _, state| match event {
            WinitEvent::Resized { size, scale_factor } => {
                state.finish_layout_grab();
                let scale_changed = output.current_scale().fractional_scale() != scale_factor;
                let mode = Mode {
                    size,
                    refresh: match &state.backend { Backend::Winit(w) => nested_refresh(&w.backend), _ => 60_000 },
                };
                output.change_current_state(Some(mode), None, Some(Scale::Fractional(scale_factor)), None);
                output.set_preferred(mode);
                state.relayout_output(&output);
                // The host may announce its scale after Xwayland starts. Do
                // not leave X11 at the initial 1x, or restart XSettings for
                // ordinary host-window resizes where the scale is unchanged.
                if scale_changed {
                    state.apply_xwayland_scale();
                }
                state.ui.mark_dirty();
            }
            WinitEvent::Input(event) => {
                if !synthetic_input { state.process_input_event(event); }
            }
            WinitEvent::Redraw => render(state),
            WinitEvent::CloseRequested => state.loop_signal.stop(),
            WinitEvent::Focus(_) => {}
        })?;

    event_loop.run(Some(Duration::from_nanos(1_000_000_000 / 240)), &mut state, |state| {
        state.refresh();
        if let Backend::Winit(w) = &mut state.backend {
            w.backend.window().request_redraw();
        }
    })?;
    Ok(())
}

// Advertise the host monitor's actual refresh; presentation remains host-paced.
fn nested_refresh(backend: &WinitGraphicsBackend<GlesRenderer>) -> i32 {
    backend.window().current_monitor().and_then(|m| m.current_video_mode())
        .and_then(|m| m.refresh_rate_millihertz()).map_or(60_000, |r| r.get() as i32)
}

fn render(state: &mut Lumen) {
    let output = match &state.backend {
        Backend::Winit(w) => w.output.clone(),
        _ => None,
    };
    let Some(output) = output else {
        return;
    };
    let ui_wants = state.ui.tick();
    let needed = matches!(&state.backend, Backend::Winit(w) if w.redraw_needed) || ui_wants;
    if !needed {
        // No new damage does not mean every client became invisible. Empty
        // states clear their primary output and incorrectly throttle pending
        // frame callbacks for one second, stalling the end of a resize.
        let states = match &state.backend {
            Backend::Winit(w) => w.last_states.clone(),
            _ => unreachable!(),
        };
        super::post_repaint(state, &output, state.clock.now().into(), &states);
        return;
    }
    super::pre_repaint(state, &output, state.clock.now());
    let t = std::time::Instant::now();
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if let Ok(mut last) = LAST.lock() {
        if state.ui.launcher.animating() && let Some(prev) = *last {
            tracing::debug!(interval = ?t.duration_since(prev), "anim frame");
        }
        *last = Some(t);
    }
    crate::ui::begin_frame(std::time::Instant::now());
    let scene = crate::render::output_elements(state, &output);
    if t.elapsed() > Duration::from_millis(3) {
        tracing::debug!(elapsed = ?t.elapsed(), "slow scene build");
    }
    let Backend::Winit(w) = &mut state.backend else {
        return;
    };
    w.redraw_needed = scene.animating;
    // bind handles native-window resizing before EGL latches the back buffer.
    // In this Smithay revision GlesRenderer::bind only creates a target; it
    // does not make the EGL surface current. Scene uploads can leave the
    // context surfaceless, where querying BUFFER_AGE_EXT fails with BAD_SURFACE.
    if let Err(err) = prepare_frame(&mut w.backend) {
        w.redraw_needed = true;
        warn!("winit prepare failed: {err}");
        return;
    }
    let age = w.backend.buffer_age().unwrap_or(0);
    let tracker = w.damage_tracker.as_mut().unwrap();
    let result = match w.backend.bind() {
        Ok((renderer, mut fb)) => tracker
            .render_output(renderer, &mut fb, age, &scene.elements, [0.05, 0.05, 0.06, 1.0])
            .map(|r| (r.damage.cloned(), r.states)),
        Err(err) => {
            w.redraw_needed = true;
            warn!("winit bind failed: {err}");
            return;
        }
    };
    match result {
        Ok((damage, states)) => {
            if let Err(err) = w.backend.submit(damage.as_deref()) {
                w.redraw_needed = true;
                warn!("winit submit failed: {err}");
                return;
            }
            w.last_states = states.clone();
            let mut feedback = super::take_presentation_feedback(state, &output, &states);
            feedback.presented::<_, smithay::utils::Monotonic>(
                state.clock.now(),
                smithay::wayland::presentation::Refresh::fixed(Duration::from_millis(16)),
                0,
                smithay::reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind::Vsync,
            );
            super::post_repaint(state, &output, state.clock.now().into(), &states);
        }
        Err(err) => {
            w.redraw_needed = true;
            warn!("render failed: {err:?}");
        }
    }
}

fn prepare_frame(backend: &mut WinitGraphicsBackend<GlesRenderer>) -> Result<(), Box<dyn std::error::Error>> {
    drop(backend.bind()?);
    let surface = backend.egl_surface() as *const smithay::backend::egl::EGLSurface;
    // SAFETY: renderer() borrows only the renderer field and cannot move or
    // modify the separate EGLSurface. Both live in this backend throughout the
    // call, and this renderer/context is used only on the event-loop thread.
    unsafe { backend.renderer().egl_context().make_current_with_surface(&*surface)?; }
    Ok(())
}

fn render_dev_id(renderer: &GlesRenderer) -> u64 {
    EGLDevice::device_for_display(renderer.egl_context().display())
        .ok()
        .and_then(|d| d.try_get_render_node().ok().flatten())
        .map(|n| n.dev_id())
        .unwrap_or(0)
}
