pub mod udev;
pub mod winit;

use std::{collections::HashMap, path::PathBuf, time::Duration};

use smithay::{
    backend::{
        allocator::{Fourcc, dmabuf::Dmabuf},
        renderer::{
            Bind, ExportMem, ImportDma, Offscreen, TextureMapping,
            damage::OutputDamageTracker,
            element::{RenderElementStates, default_primary_scanout_output_compare},
            gles::{GlesRenderer, GlesTexture},
        },
    },
    desktop::{
        layer_map_for_output,
        utils::{
            OutputPresentationFeedback, surface_presentation_feedback_flags_from_states,
            surface_primary_scanout_output, update_surface_primary_scanout_output, with_surfaces_surface_tree,
        },
    },
    input::{keyboard::LedState, pointer::CursorImageStatus},
    output::Output,
    reexports::wayland_server::{Client, Resource, backend::ClientId, protocol::wl_surface::WlSurface},
    utils::{Logical, Monotonic, Physical, Point, Rectangle, Scale, Size, Time, Transform},
    wayland::{
        commit_timing::CommitTimerBarrierStateUserData,
        compositor::{CompositorHandler, SurfaceData},
        fifo::FifoBarrierCachedState,
        fractional_scale::with_fractional_scale,
    },
};

use crate::state::{Lumen, ostate};

pub enum Backend {
    Winit(winit::WinitData),
    Udev(udev::UdevData),
}

impl Backend {
    pub fn seat_name(&self) -> String {
        match self {
            Backend::Winit(_) => "winit".into(),
            Backend::Udev(u) => u.seat_name(),
        }
    }

    pub fn renderer(&mut self) -> &mut GlesRenderer {
        match self {
            Backend::Winit(w) => w.backend.renderer(),
            Backend::Udev(u) => &mut u.renderer,
        }
    }

    pub fn early_import(&mut self, surface: &WlSurface) {
        if let Backend::Udev(u) = self {
            u.early_import(surface);
        }
    }

    pub fn import_dmabuf(&mut self, dmabuf: &Dmabuf) -> bool {
        self.renderer().import_dmabuf(dmabuf, None).is_ok()
    }

    pub fn update_led_state(&mut self, leds: LedState) {
        if let Backend::Udev(u) = self {
            for kb in &mut u.keyboards {
                kb.led_update(leds.into());
            }
        }
    }

    pub fn gpu_name(&self) -> String {
        match self {
            Backend::Winit(_) => "Nested (host compositor)".into(),
            Backend::Udev(u) => u.gpu_name(),
        }
    }

    pub fn reconfigure_inputs(&mut self, cfg: &crate::config::Input) {
        if let Backend::Udev(u) = self {
            for d in &mut u.devices {
                udev::configure_device(d, cfg);
            }
        }
    }

    pub fn change_vt(&mut self, vt: i32) {
        if let Backend::Udev(u) = self {
            u.change_vt(vt);
        }
    }

    pub fn set_hdr(&mut self, output: &Output, on: bool) {
        match self {
            Backend::Udev(u) => u.set_hdr(output, on),
            Backend::Winit(_) => {
                let _ = on;
                tracing::info!("HDR needs a real display (run Lumen from the login screen)");
            }
        }
    }
}

pub fn queue_redraw(state: &mut Lumen, output: &Output) {
    match &mut state.backend {
        Backend::Winit(w) => w.redraw_needed = true,
        Backend::Udev(_) => udev::queue_redraw(state, output),
    }
}

fn for_each_surface(state: &Lumen, output: &Output, mut f: impl FnMut(&WlSurface, &SurfaceData)) {
    for window in state.space().elements() {
        window.with_surfaces(|s, d| f(s, d));
    }
    let map = layer_map_for_output(output);
    for layer in map.layers() {
        layer.with_surfaces(|s, d| f(s, d));
    }
    drop(map);
    if let CursorImageStatus::Surface(s) = &state.cursor_status {
        with_surfaces_surface_tree(s, |s, d| f(s, d));
    }
    if let Some(s) = &state.dnd_icon {
        with_surfaces_surface_tree(s, |s, d| f(s, d));
    }
    if let Some(lock) = ostate(output).lock_surface.borrow().as_ref() {
        with_surfaces_surface_tree(lock.wl_surface(), |s, d| f(s, d));
    }
}

/// Releases commit-timing barriers whose target time has arrived.
pub fn pre_repaint(state: &mut Lumen, output: &Output, target: Time<Monotonic>) {
    #[allow(clippy::mutable_key_type)]
    let mut clients: HashMap<ClientId, Client> = HashMap::new();
    for_each_surface(state, output, |surface, data| {
        if let Some(mut timer) = data
            .data_map
            .get::<CommitTimerBarrierStateUserData>()
            .map(|t| t.lock().unwrap())
        {
            timer.signal_until(target);
            if let Some(client) = surface.client() {
                clients.insert(client.id(), client);
            }
        }
    });
    let dh = state.display_handle.clone();
    for client in clients.into_values() {
        state.client_compositor_state(&client).blocker_cleared(state, &dh);
    }
}

/// Frame callbacks, FIFO barriers and scale hints after a frame went out.
pub fn post_repaint(state: &mut Lumen, output: &Output, time: Duration, states: &RenderElementStates) {
    for_each_surface(state, output, |surface, data| {
        update_surface_primary_scanout_output(
            surface,
            output,
            data,
            None,
            states,
            default_primary_scanout_output_compare,
        );
    });

    #[allow(clippy::mutable_key_type)]
    let mut clients: HashMap<ClientId, Client> = HashMap::new();
    for_each_surface(state, output, |surface, data| {
        let primary = surface_primary_scanout_output(surface, data);
        if let Some(o) = primary.as_ref() {
            with_fractional_scale(data, |fs| fs.set_preferred_scale(o.current_scale().fractional_scale()));
        }
        if primary.as_ref().is_none_or(|o| o == output) {
            let barrier = data
                .cached_state
                .get::<FifoBarrierCachedState>()
                .current()
                .barrier
                .take();
            if let Some(barrier) = barrier {
                barrier.signal();
                if let Some(client) = surface.client() {
                    clients.insert(client.id(), client);
                }
            }
        }
    });
    let dh = state.display_handle.clone();
    for client in clients.into_values() {
        state.client_compositor_state(&client).blocker_cleared(state, &dh);
    }

    let throttle = Some(Duration::from_secs(1));
    for window in state.space().elements() {
        if state.space().outputs_for_element(window).contains(output) {
            window.send_frame(output, time, throttle, surface_primary_scanout_output);
        }
    }
    // Windows on hidden workspaces still get throttled callbacks so they
    // don't stall forever, just at a slow rate.
    for (i, space) in state.workspaces.iter().enumerate() {
        if i != state.active_ws {
            for window in space.elements() {
                window.send_frame(output, time, throttle, |_, _| Some(output.clone()));
            }
        }
    }
    let map = layer_map_for_output(output);
    for layer in map.layers() {
        layer.send_frame(output, time, throttle, surface_primary_scanout_output);
    }
    drop(map);
    let send_tree = |s: &WlSurface| {
        smithay::desktop::utils::send_frames_surface_tree(s, output, time, throttle, |_, _| Some(output.clone()));
    };
    if let CursorImageStatus::Surface(s) = &state.cursor_status {
        send_tree(s);
    }
    if let Some(s) = &state.dnd_icon {
        send_tree(s);
    }
    if let Some(lock) = ostate(output).lock_surface.borrow().as_ref() {
        send_tree(lock.wl_surface());
    }
}

pub fn take_presentation_feedback(state: &Lumen, output: &Output, states: &RenderElementStates) -> OutputPresentationFeedback {
    let mut feedback = OutputPresentationFeedback::new(output);
    for window in state.space().elements() {
        if state.space().outputs_for_element(window).contains(output) {
            window.take_presentation_feedback(&mut feedback, surface_primary_scanout_output, |surface, _| {
                surface_presentation_feedback_flags_from_states(surface, None, states)
            });
        }
    }
    let map = layer_map_for_output(output);
    for layer in map.layers() {
        layer.take_presentation_feedback(&mut feedback, surface_primary_scanout_output, |surface, _| {
            surface_presentation_feedback_flags_from_states(surface, None, states)
        });
    }
    feedback
}

/// Renders `output` to a PNG in `~/Pictures/Screenshots` and returns its path.
pub fn screenshot(state: &mut Lumen, output: &Output) -> Result<PathBuf, String> {
    let path = new_screenshot_path()?;
    screenshot_to(state, output, &path)?;
    Ok(path)
}

/// A new timestamped path in `~/Pictures/Screenshots`.
pub fn new_screenshot_path() -> Result<PathBuf, String> {
    let dir = dirs_pictures().join("Screenshots");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = chrono::Local::now().format("Screenshot %Y-%m-%d %H-%M-%S.png").to_string();
    Ok(dir.join(name))
}

pub fn screenshot_to(state: &mut Lumen, output: &Output, path: &std::path::Path) -> Result<(), String> {
    screenshot_image(state, output)?.save(path).map_err(|e| e.to_string())
}

fn screenshot_image(state: &mut Lumen, output: &Output) -> Result<image::RgbaImage, String> {
    let mode = output.current_mode().ok_or("output has no mode")?;
    // Scene coordinates are already oriented in desktop space. Render to an
    // upright target, swapping width/height for portrait outputs, rather than
    // using the untransformed scanout buffer dimensions.
    let size = output.current_transform().transform_size(mode.size);
    let scale = output.current_scale().fractional_scale();
    crate::ui::begin_frame(std::time::Instant::now());
    let scene = crate::render::output_elements_for_capture(state, output);
    screenshot_elements(state.backend.renderer(), size, scale, &scene.elements)
}

pub(crate) fn screenshot_elements(renderer: &mut GlesRenderer, size: Size<i32, Physical>, scale: f64, elements: &[crate::render::LumenElement]) -> Result<image::RgbaImage, String> {
    if size.w <= 0 || size.h <= 0 { return Err("empty screenshot".into()); }
    let buffer_size = size.to_logical(1).to_buffer(1, Transform::Normal);
    let mut texture: GlesTexture = renderer
        .create_buffer(Fourcc::Abgr8888, buffer_size)
        .map_err(|e| e.to_string())?;
    let mut tracker = OutputDamageTracker::new(size, scale, Transform::Normal);
    let (data, flipped) = {
        let mut fb = renderer.bind(&mut texture).map_err(|e| e.to_string())?;
        tracker
            .render_output(renderer, &mut fb, 0, elements, [0.0, 0.0, 0.0, 1.0])
            .map_err(|e| format!("{e:?}"))?;
        let mapping = renderer
            .copy_framebuffer(&fb, Rectangle::from_size(buffer_size), Fourcc::Abgr8888)
            .map_err(|e| e.to_string())?;
        let flipped = mapping.flipped();
        let data = renderer.map_texture(&mapping).map_err(|e| e.to_string())?.to_vec();
        (data, flipped)
    };
    let (w, h) = (size.w as u32, size.h as u32);
    let mut img = image::RgbaImage::from_raw(w, h, data).ok_or("bad screenshot buffer")?;
    // GL reads bottom-up; the mapping reports whether that's already corrected.
    if !flipped {
        img = image::imageops::flip_vertical(&img);
    }
    for px in img.pixels_mut() {
        px[3] = 255;
    }
    Ok(img)
}

/// Convert a global logical selection into a clipped output pixel rectangle.
/// Round the edges separately to retain all pixels at fractional scales.
pub(crate) fn screenshot_pixel_rect(area: Rectangle<i32, Logical>, output: Rectangle<i32, Logical>, scale: f64, size: (u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let intersection = area.intersection(output)?;
    let local = intersection.loc - output.loc;
    let x = (local.x as f64 * scale).floor().clamp(0.0, size.0 as f64) as u32;
    let y = (local.y as f64 * scale).floor().clamp(0.0, size.1 as f64) as u32;
    let right = ((local.x + intersection.size.w) as f64 * scale).ceil().clamp(0.0, size.0 as f64) as u32;
    let bottom = ((local.y + intersection.size.h) as f64 * scale).ceil().clamp(0.0, size.1 as f64) as u32;
    (right > x && bottom > y).then_some((x, y, right - x, bottom - y))
}

pub fn screenshot_region_to(state: &mut Lumen, area: Rectangle<i32, Logical>, path: &std::path::Path) -> Result<(), String> {
    let outputs: Vec<_> = state.outputs.iter().filter_map(|o| {
        let geo = state.output_geometry(o)?;
        let intersection = area.intersection(geo)?;
        Some((o.clone(), geo, intersection))
    }).collect();
    if outputs.is_empty() { return Err("selection does not intersect a display".into()); }
    // A single output keeps its native pixels exactly, with no resampling.
    if outputs.len() == 1 {
        let (output, geo, _) = &outputs[0];
        let img = screenshot_image(state, output)?;
        let (x, y, w, h) = screenshot_pixel_rect(area, *geo, output.current_scale().fractional_scale(), img.dimensions()).ok_or("empty selection")?;
        return image::imageops::crop_imm(&img, x, y, w, h).to_image().save(path).map_err(|e| e.to_string());
    }
    // A selection spanning outputs uses the highest output scale; lower DPI
    // portions are resampled, and gaps between outputs remain black.
    let scale = outputs.iter().map(|(o, _, _)| o.current_scale().fractional_scale()).fold(1.0, f64::max);
    let size = area.size.to_f64().to_physical(scale).to_i32_ceil::<i32>();
    if size.w <= 0 || size.h <= 0 || i64::from(size.w) * i64::from(size.h) > 100_000_000 { return Err("selection dimensions are too large".into()); }
    let mut result = image::RgbaImage::from_pixel(size.w as u32, size.h as u32, image::Rgba([0, 0, 0, 255]));
    for (output, geo, intersection) in outputs {
        let img = screenshot_image(state, &output)?;
        let (x, y, w, h) = screenshot_pixel_rect(area, geo, output.current_scale().fractional_scale(), img.dimensions()).ok_or("empty selection")?;
        let crop = image::imageops::crop_imm(&img, x, y, w, h).to_image();
        let local = intersection.loc - area.loc;
        let left = (local.x as f64 * scale).round() as u32;
        let top = (local.y as f64 * scale).round() as u32;
        let right = ((local.x + intersection.size.w) as f64 * scale).round() as u32;
        let bottom = ((local.y + intersection.size.h) as f64 * scale).round() as u32;
        let crop = image::imageops::resize(&crop, right - left, bottom - top, image::imageops::FilterType::Triangle);
        image::imageops::replace(&mut result, &crop, i64::from(left), i64::from(top));
    }
    result.save(path).map_err(|e| e.to_string())
}

/// Render only the chosen window and its server decoration. This captures
/// unoccluded content even when another window overlaps it, without raising it.
pub fn screenshot_window_to(state: &mut Lumen, window: &smithay::desktop::Window, path: &std::path::Path) -> Result<(), String> {
    let frame = state.frame_rect(window).ok_or("window is no longer mapped")?;
    let output = state.output_for_window(window).ok_or("window has no display")?;
    let scale = Scale::from(output.current_scale().fractional_scale());
    let size = frame.size.to_f64().to_physical(scale).to_i32_round();
    let loc = state.space().element_location(window).ok_or("window is no longer visible")?;
    let render_loc = (loc - window.geometry().loc - frame.loc).to_f64().to_physical(scale).to_i32_round();
    let title = crate::handlers::xdg::window_title(window);
    let app_id = crate::handlers::xdg::window_app_id(window);
    let maximized = crate::state::wstate(window).mode.get() != crate::state::WindowMode::Floating;
    let focused = state.focused_window().as_ref() == Some(window);
    let bar_h = crate::shell::titlebar_height(window);
    crate::ui::begin_frame(std::time::Instant::now());
    let renderer = state.backend.renderer();
    let mut elements = Vec::new();
    if bar_h > 0 {
        let bar = Rectangle::new((0, 0).into(), (frame.size.w, bar_h).into());
        if let Some(e) = state.ui.titlebar_element(renderer, window.id(), &title, &app_id, bar, focused, maximized, scale.x, 1.0) { elements.push(e); }
    }
    let content = Rectangle::new(Point::<i32, Logical>::from((0, bar_h)).to_f64().to_physical(scale).to_i32_round(), window.geometry().size.to_f64().to_physical(scale).to_i32_round());
    let clip = crate::render::window_clip(window, content, state.theme.radius, scale, size.h);
    crate::render::window_elements(renderer, window, render_loc, scale, 1.0, None, clip, &mut elements);
    screenshot_elements(renderer, size, scale.x, &elements)?.save(path).map_err(|e| e.to_string())
}

fn dirs_pictures() -> PathBuf {
    let home = crate::config::home();
    let user_dirs = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    for line in user_dirs.lines() {
        if let Some(v) = line.strip_prefix("XDG_PICTURES_DIR=") {
            let v = v.trim_matches('"').replace("$HOME", &home.to_string_lossy());
            return PathBuf::from(v);
        }
    }
    home.join("Pictures")
}

#[cfg(test)]
mod screenshot_tests {
    use super::*;
    #[test]
    fn crop_uses_output_origin_and_fractional_scale() {
        let output = Rectangle::new((-1280, 240).into(), (1280, 720).into());
        let area = Rectangle::new((-1279, 241).into(), (101, 51).into());
        assert_eq!(screenshot_pixel_rect(area, output, 1.25, (1600, 900)), Some((1, 1, 127, 64)));
        assert_eq!(screenshot_pixel_rect(output, output, 1.25, (1600, 900)), Some((0, 0, 1600, 900)));
    }
    #[test]
    fn crop_clips_edges_and_rejects_disjoint_outputs() {
        let output = Rectangle::new((1920, 0).into(), (1080, 1920).into());
        let area = Rectangle::new((1900, -20).into(), (120, 80).into());
        assert_eq!(screenshot_pixel_rect(area, output, 2.0, (2160, 3840)), Some((0, 0, 200, 120)));
        assert_eq!(screenshot_pixel_rect(Rectangle::new((0, 0).into(), (100, 100).into()), output, 2.0, (2160, 3840)), None);
    }
    #[test]
    fn portrait_capture_dimensions_follow_output_transform() {
        let size: Size<i32, Physical> = (3840, 2160).into();
        assert_eq!(Transform::_90.transform_size(size), (2160, 3840).into());
        assert_eq!(Transform::Flipped270.transform_size(size), (2160, 3840).into());
    }
}
