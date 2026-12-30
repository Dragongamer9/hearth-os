//! Compositor-owned screenshot selection. All geometry is in global logical
//! coordinates until the backend converts it to output pixels.

use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::{Path, PathBuf}};

use smithay::{
    backend::{input::{ButtonState, InputTime, KeyState}, renderer::element::{Id, Kind, solid::SolidColorRenderElement}},
    desktop::Window,
    input::{keyboard::Keysym, pointer::{CursorImageStatus, MotionEvent}},
    output::Output,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
};

use crate::{render::LumenElement, state::Lumen};

#[derive(Default)]
pub struct ScreenshotState {
    selection: Option<Selection>,
    // A cancellation can happen before release: never send the unmatched
    // release (or a held selection button) to the window underneath.
    buttons: Vec<u32>,
    toolbar_cache: Option<(String, smithay::backend::renderer::element::memory::MemoryRenderBuffer)>,
}

struct Selection {
    path: PathBuf,
    window_mode: bool,
    anchor: Option<Point<f64, Logical>>,
    pointer: Point<f64, Logical>,
    window: Option<Window>,
    chosen: bool,
    area: Option<Rectangle<i32, Logical>>,
    edit: Option<(u8, Point<f64, Logical>, Rectangle<i32, Logical>)>,
    toolbar_output: Output,
    toolbar_press: Option<CaptureAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureAction { Cancel, Redraw, Capture }

fn toolbar_rect(geo: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let width = 600.min((geo.size.w - 24).max(1));
    Rectangle::new((geo.loc.x + (geo.size.w - width) / 2, geo.loc.y + (geo.size.h - 114).max(0)).into(), (width, 94).into())
}

fn toolbar_button(bar: Rectangle<i32, Logical>, action: CaptureAction) -> Rectangle<i32, Logical> {
    let width = (bar.size.w - 40) / 3;
    let index = match action { CaptureAction::Cancel => 0, CaptureAction::Redraw => 1, CaptureAction::Capture => 2 };
    Rectangle::new((bar.loc.x + 12 + index * (width + 8), bar.loc.y + 48).into(), (width, 34).into())
}

// Bit mask for crop handles: left/right/top/bottom. Zero means move the crop.
fn crop_edges(rect: Rectangle<i32, Logical>, pos: Point<f64, Logical>) -> u8 {
    let near = |a: f64, b: i32| (a - b as f64).abs() <= 12.0;
    if pos.x < (rect.loc.x - 12) as f64 || pos.x > (rect.loc.x + rect.size.w + 12) as f64
        || pos.y < (rect.loc.y - 12) as f64 || pos.y > (rect.loc.y + rect.size.h + 12) as f64 { return 0; }
    let left = near(pos.x, rect.loc.x) && (!near(pos.x, rect.loc.x + rect.size.w)
        || (pos.x - rect.loc.x as f64).abs() <= (pos.x - (rect.loc.x + rect.size.w) as f64).abs());
    let right = !left && near(pos.x, rect.loc.x + rect.size.w);
    let top = near(pos.y, rect.loc.y) && (!near(pos.y, rect.loc.y + rect.size.h)
        || (pos.y - rect.loc.y as f64).abs() <= (pos.y - (rect.loc.y + rect.size.h) as f64).abs());
    let bottom = !top && near(pos.y, rect.loc.y + rect.size.h);
    u8::from(left) | (u8::from(right) << 1) | (u8::from(top) << 2) | (u8::from(bottom) << 3)
}

fn edit_crop(rect: Rectangle<i32, Logical>, edges: u8, delta: Point<i32, Logical>) -> Rectangle<i32, Logical> {
    if edges == 0 { return Rectangle::new(rect.loc + delta, rect.size); }
    let (mut l, mut t, mut r, mut b) = (rect.loc.x, rect.loc.y, rect.loc.x + rect.size.w, rect.loc.y + rect.size.h);
    if edges & 1 != 0 { l = (l + delta.x).min(r - 1); }
    if edges & 2 != 0 { r = (r + delta.x).max(l + 1); }
    if edges & 4 != 0 { t = (t + delta.y).min(b - 1); }
    if edges & 8 != 0 { b = (b + delta.y).max(t + 1); }
    Rectangle::new((l, t).into(), (r - l, b - t).into())
}

/// Socket names are encoded, not sanitized, so distinct sockets cannot alias.
pub fn request_path(socket: &OsStr) -> PathBuf {
    let name = Path::new(socket).file_name().unwrap_or(socket);
    let key: String = name.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    crate::config::state_dir().join(format!("screenshot-request-{key}"))
}

pub fn report(path: &Path, status: &str) {
    if !path.is_absolute() { return; }
    let mut name = path.as_os_str().to_os_string();
    name.push(".status");
    let _ = std::fs::write(PathBuf::from(name), status);
}

pub fn is_tool(window: &Window) -> bool {
    crate::handlers::xdg::window_app_id(window) == "lumen-screenshot"
}

/// Outward rounding includes every pixel touched by a drag, in either direction.
pub fn drag_rect(a: Point<f64, Logical>, b: Point<f64, Logical>) -> Option<Rectangle<i32, Logical>> {
    if (a.x - b.x).abs() < 1.0 || (a.y - b.y).abs() < 1.0 { return None; }
    let (x, y) = (a.x.min(b.x).floor() as i32, a.y.min(b.y).floor() as i32);
    Some(Rectangle::new((x, y).into(), ((a.x.max(b.x).ceil() as i32 - x), (a.y.max(b.y).ceil() as i32 - y)).into()))
}

impl Lumen {
    pub fn screenshot_active(&self) -> bool { self.screenshot.selection.is_some() }

    fn screenshot_window_at(&self, pos: Point<f64, Logical>) -> Option<Window> {
        self.space().elements().rev().find(|w| {
            !is_tool(w) && crate::shell::is_managed(w)
                && self.frame_rect(w).is_some_and(|r| r.to_f64().contains(pos))
        }).cloned()
    }

    pub fn start_screenshot(&mut self, path: &Path, mode: &str) -> Result<(), String> {
        if !path.is_absolute() || path.file_name().is_none() { return Err("an absolute image path is required".into()); }
        if !matches!(mode, "full" | "selection" | "window") { return Err("unknown screenshot mode".into()); }
        if self.locked || self.greeter.is_some() || self.auth.is_some() { return Err("screenshot unavailable while the session is locked or authenticating".into()); }
        if self.screenshot_active() || self.pointer.is_grabbed() { return Err("finish the current selection or pointer operation first".into()); }
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
        if mode == "full" {
            let output = self.output_under(self.pointer.current_location()).ok_or("no display available")?;
            crate::backend::screenshot_to(self, &output, path)?;
            report(path, "saved");
            return Ok(());
        }
        let pointer = self.pointer.current_location();
        let window = self.screenshot_window_at(pointer);
        self.ui.close_all();
        self.super_tap = false;
        let toolbar_output = self.output_under(pointer).ok_or("no display available")?;
        self.screenshot.toolbar_cache = None;
        self.screenshot.selection = Some(Selection { path: path.into(), window_mode: mode == "window", anchor: None, pointer, window,
            chosen: false, area: None, edit: None, toolbar_output, toolbar_press: None });
        self.pointer_hidden_until_motion = false;
        self.screenshot_motion(pointer, InputTime::now());
        report(path, "selecting");
        self.queue_redraw_all();
        Ok(())
    }

    pub fn cancel_screenshot(&mut self) {
        if let Some(selection) = self.screenshot.selection.take() {
            report(&selection.path, "cancelled");
            self.cursor_status = CursorImageStatus::default_named();
            self.queue_redraw_all();
        }
    }

    fn screenshot_action(&mut self, action: CaptureAction) {
        if action == CaptureAction::Cancel { self.cancel_screenshot(); return; }
        let Some(selection) = self.screenshot.selection.as_mut() else { return; };
        if action == CaptureAction::Redraw {
            selection.area = None;
            selection.chosen = false;
            selection.anchor = None;
            selection.edit = None;
            selection.window = None;
            self.queue_redraw_all();
            return;
        }
        if !selection.chosen { return; }
        let selection = self.screenshot.selection.take().unwrap();
        let result = if selection.window_mode {
            selection.window.as_ref().ok_or_else(|| "The selected window is no longer available".to_owned())
                .and_then(|window| crate::backend::screenshot_window_to(self, window, &selection.path))
        } else {
            selection.area.ok_or_else(|| "Draw an area first".to_owned())
                .and_then(|area| crate::backend::screenshot_region_to(self, area, &selection.path))
        };
        match result {
            Ok(()) => { report(&selection.path, "saved"); tracing::info!(path = ?selection.path, "screenshot saved"); }
            Err(err) => { report(&selection.path, &format!("error\n{err}")); tracing::warn!("screenshot failed: {err}"); }
        }
        self.cursor_status = CursorImageStatus::default_named();
        self.queue_redraw_all();
    }

    pub fn screenshot_key(&mut self, raw: u32, sym: Keysym, key_state: KeyState) -> bool {
        if !self.screenshot_active() { return false; }
        if self.locked || self.greeter.is_some() || self.auth.is_some() {
            self.cancel_screenshot();
            return false;
        }
        if key_state == KeyState::Pressed {
            if !self.suppressed_keys.contains(&raw) { self.suppressed_keys.push(raw); }
            match sym {
                Keysym::Escape => self.cancel_screenshot(),
                Keysym::Return | Keysym::KP_Enter => self.screenshot_action(CaptureAction::Capture),
                Keysym::r | Keysym::R => self.screenshot_action(CaptureAction::Redraw),
                _ => {}
            }
        } else {
            // A key held before selection began still needs its matching
            // release delivered to the client that received the press.
            let swallowed = self.suppressed_keys.contains(&raw);
            self.suppressed_keys.retain(|k| *k != raw);
            return swallowed;
        }
        true
    }

    /// Route motion here before client pointer constraints and resize hit tests.
    pub fn screenshot_motion(&mut self, pos: Point<f64, Logical>, time: InputTime) -> bool {
        if !self.screenshot_active() { return false; }
        if self.locked || self.greeter.is_some() || self.auth.is_some() {
            self.cancel_screenshot();
            return false;
        }
        let window = self.screenshot_window_at(pos);
        let bounds = self.outputs.iter().filter_map(|o| self.output_geometry(o)).reduce(|a, b| a.merge(b));
        if let Some(selection) = self.screenshot.selection.as_mut() {
            selection.pointer = pos;
            if selection.window_mode && !selection.chosen { selection.window = window; }
            if let Some((edges, start, rect)) = selection.edit {
                let mut changed = edit_crop(rect, edges, (pos - start).to_i32_round());
                if let Some(bounds) = bounds {
                    if edges == 0 {
                        changed.loc.x = changed.loc.x.clamp(bounds.loc.x, (bounds.loc.x + bounds.size.w - changed.size.w).max(bounds.loc.x));
                        changed.loc.y = changed.loc.y.clamp(bounds.loc.y, (bounds.loc.y + bounds.size.h - changed.size.h).max(bounds.loc.y));
                    } else if let Some(clipped) = changed.intersection(bounds) { changed = clipped; }
                }
                selection.area = Some(changed);
            } else if !selection.window_mode && let Some(anchor) = selection.anchor {
                selection.area = drag_rect(anchor, pos);
            }
        }
        let pointer = self.pointer.clone();
        pointer.motion(self, None, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
        pointer.frame(self);
        self.cursor_status = CursorImageStatus::Hidden;
        self.queue_redraw_all();
        true
    }

    pub fn screenshot_button(&mut self, button: u32, state: ButtonState) -> bool {
        let swallowed = self.screenshot.buttons.contains(&button);
        if state == ButtonState::Released { self.screenshot.buttons.retain(|b| *b != button); }
        if !self.screenshot_active() { return swallowed; }
        if state == ButtonState::Pressed && !swallowed { self.screenshot.buttons.push(button); }
        if self.locked || self.greeter.is_some() || self.auth.is_some() {
            self.cancel_screenshot();
            return true;
        }
        if button == 0x111 && state == ButtonState::Pressed {
            self.cancel_screenshot();
            return true;
        }
        if button != 0x110 { return true; }
        let hovered_window = self.screenshot.selection.as_ref().and_then(|s| self.screenshot_window_at(s.pointer));
        let bar = self.screenshot.selection.as_ref()
            .and_then(|s| self.output_geometry(&s.toolbar_output)).map(toolbar_rect);
        let selection = self.screenshot.selection.as_mut().unwrap();
        if state == ButtonState::Pressed {
            if let Some(bar) = bar && bar.to_f64().contains(selection.pointer) {
                selection.toolbar_press = [CaptureAction::Cancel, CaptureAction::Redraw, CaptureAction::Capture]
                    .into_iter().find(|&action| toolbar_button(bar, action).to_f64().contains(selection.pointer));
            } else if !selection.window_mode {
                if let Some(rect) = selection.area.filter(|_| selection.chosen)
                    && (crop_edges(rect, selection.pointer) != 0 || rect.to_f64().contains(selection.pointer)) {
                    selection.edit = Some((crop_edges(rect, selection.pointer), selection.pointer, rect));
                } else {
                    selection.area = None;
                    selection.chosen = false;
                    selection.anchor = Some(selection.pointer);
                }
            } else {
                selection.chosen = false;
                selection.window = hovered_window;
                selection.anchor = Some(selection.pointer);
            }
        } else if let Some(action) = selection.toolbar_press.take() {
            if bar.is_some_and(|bar| toolbar_button(bar, action).to_f64().contains(selection.pointer)) {
                self.screenshot_action(action);
            }
        } else if selection.edit.take().is_some() || selection.anchor.take().is_some() {
            selection.chosen = if selection.window_mode { selection.window.is_some() } else { selection.area.is_some() };
        }
        self.queue_redraw_all();
        true
    }

    pub fn screenshot_overlay(&mut self, output: &Output) -> Vec<LumenElement> {
        let mut out = Vec::new();
        if self.locked || self.greeter.is_some() || self.auth.is_some() { return out; }
        let Some(selection) = &self.screenshot.selection else { return out; };
        let Some(geo) = self.output_geometry(output) else { return out; };
        let scale = output.current_scale().fractional_scale();
        let rect = if selection.window_mode {
            selection.window.as_ref().and_then(|w| self.frame_rect(w))
        } else { selection.area };
        let hole = rect.and_then(|r| r.intersection(geo));
        let mut solid = |r: Rectangle<i32, Logical>, color: [f32; 4]| {
            if r.size.w <= 0 || r.size.h <= 0 { return; }
            // Round shared edges, not each rectangle's width independently;
            // otherwise fractional scaling leaves bright one-pixel seams.
            let start = (r.loc - geo.loc).to_f64().to_physical(scale).to_i32_round();
            let end = (r.loc - geo.loc + r.size.to_point()).to_f64().to_physical(scale).to_i32_round();
            let local = Rectangle::new(start, (end - start).to_size());
            out.push(LumenElement::Solid(SolidColorRenderElement::new(Id::new(), local, 0, color, Kind::Unspecified)));
        };
        // The crosshair is drawn first because scenes are front to back.
        let p = selection.pointer.to_i32_round();
        let bar = self.output_geometry(&selection.toolbar_output).map(toolbar_rect);
        if geo.contains(p) && !bar.is_some_and(|bar| bar.contains(p)) {
            solid(Rectangle::new((p.x - 9, p.y).into(), (19, 1).into()), [1.0; 4]);
            solid(Rectangle::new((p.x, p.y - 9).into(), (1, 19).into()), [1.0; 4]);
            solid(Rectangle::new((p.x - 10, p.y - 1).into(), (21, 3).into()), [0.0, 0.0, 0.0, 0.85]);
            solid(Rectangle::new((p.x - 1, p.y - 10).into(), (3, 21).into()), [0.0, 0.0, 0.0, 0.85]);
        }
        let dim = [0.0, 0.0, 0.0, 0.48];
        if let Some(hole) = hole {
            let (x, y, w, h) = (hole.loc.x, hole.loc.y, hole.size.w, hole.size.h);
            // Eight visible crop handles; hit targets are much larger than the
            // markers. Keep them anchored to the real selection across outputs.
            if !selection.window_mode && let Some(rect) = rect {
                for (hx, hy) in [(0, 0), (rect.size.w / 2, 0), (rect.size.w, 0), (0, rect.size.h / 2),
                    (rect.size.w, rect.size.h / 2), (0, rect.size.h), (rect.size.w / 2, rect.size.h), (rect.size.w, rect.size.h)] {
                    let center = rect.loc + Point::from((hx, hy));
                    if geo.contains(center) {
                        solid(Rectangle::new(center - Point::from((3, 3)), (6, 6).into()), [1.0; 4]);
                        solid(Rectangle::new(center - Point::from((5, 5)), (10, 10).into()), [0.05, 0.12, 0.2, 1.0]);
                    }
                }
            }
            for edge in [Rectangle::new((x, y).into(), (w, 2.min(h)).into()), Rectangle::new((x, y + h - 2.min(h)).into(), (w, 2.min(h)).into()), Rectangle::new((x, y).into(), (2.min(w), h).into()), Rectangle::new((x + w - 2.min(w), y).into(), (2.min(w), h).into())] { solid(edge, [1.0; 4]); }
            solid(Rectangle::new(geo.loc, (geo.size.w, y - geo.loc.y).into()), dim);
            solid(Rectangle::new((geo.loc.x, y + h).into(), (geo.size.w, geo.loc.y + geo.size.h - y - h).into()), dim);
            solid(Rectangle::new((geo.loc.x, y).into(), (x - geo.loc.x, h).into()), dim);
            solid(Rectangle::new((x + w, y).into(), (geo.loc.x + geo.size.w - x - w, h).into()), dim);
        } else { solid(geo, dim); }

        use lumen_ui::canvas::{Align, Canvas, Weight};
        use smithay::backend::{allocator::Fourcc, renderer::element::memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement}};
        if output != &selection.toolbar_output { return out; }
        let Some(bar) = bar else { return out; };
        let label = if selection.chosen {
            if selection.window_mode { "Window selected · Enter to capture".to_owned() }
            else { rect.map(|r| {
                let displays: Vec<_> = self.outputs.iter().filter_map(|o| {
                    let geo = self.output_geometry(o)?;
                    r.intersection(geo)?;
                    Some((o, geo))
                }).collect();
                let (w, h) = if displays.len() == 1 {
                    let (o, geo) = displays[0];
                    let mode = o.current_mode().unwrap();
                    let size = o.current_transform().transform_size(mode.size);
                    crate::backend::screenshot_pixel_rect(r, geo, o.current_scale().fractional_scale(), (size.w as u32, size.h as u32))
                        .map(|(_, _, w, h)| (w, h)).unwrap_or((0, 0))
                } else {
                    let scale = displays.iter().map(|(o, _)| o.current_scale().fractional_scale()).fold(1.0, f64::max);
                    ((r.size.w as f64 * scale).ceil() as u32, (r.size.h as f64 * scale).ceil() as u32)
                };
                format!("{w} × {h} px · Drag edges or inside to adjust")
            }).unwrap_or_default() }
        } else if selection.window_mode { "Click a window to select it".to_owned() }
        else { "Drag to select an area".to_owned() };
        let hover = [CaptureAction::Cancel, CaptureAction::Redraw, CaptureAction::Capture].into_iter()
            .find(|&a| toolbar_button(bar, a).to_f64().contains(selection.pointer));
        let ready = selection.chosen;
        let palette = &self.ui.palette;
        let key = format!("{label}/{}/{scale}/{hover:?}/{ready}/{:?}", bar.size.w, palette.primary);
        let px = ((bar.size.w as f64 * scale).round() as i32, (bar.size.h as f64 * scale).round() as i32);
        if self.screenshot.toolbar_cache.as_ref().is_none_or(|(cached, _)| cached != &key) {
            let mut canvas = Canvas::new(bar.size.w as f32, bar.size.h as f32, scale as f32);
            { canvas.rounded_rect(0.0, 0.0, bar.size.w as f32, bar.size.h as f32, 18.0, palette.surface_container_high); canvas.rounded_rect_outline(0.0, 0.0, bar.size.w as f32, bar.size.h as f32, 18.0, 1.0, palette.outline_variant) };
            canvas.rounded_rect_outline(0.0, 0.0, bar.size.w as f32, bar.size.h as f32, 18.0, 1.0, palette.outline);
            canvas.text(&self.ui.fonts, &label, bar.size.w as f32 / 2.0, 25.0, 14.0, Weight::Medium, Align::Center, palette.on_surface);
            for (action, text) in [(CaptureAction::Cancel, "Cancel · Esc"), (CaptureAction::Redraw, "Reselect · R"), (CaptureAction::Capture, "Capture · Enter")] {
                let button = toolbar_button(bar, action);
                let (x, y, w, h) = ((button.loc.x - bar.loc.x) as f32, (button.loc.y - bar.loc.y) as f32, button.size.w as f32, button.size.h as f32);
                let enabled = action != CaptureAction::Capture || ready;
                let bg = if action == CaptureAction::Capture && enabled { palette.accent_fill().0 }
                    else if hover == Some(action) && enabled { palette.secondary_container } else { palette.surface_container };
                let fg = if action == CaptureAction::Capture && enabled { palette.accent_fill().1 }
                    else if enabled { palette.on_surface } else { palette.on_surface_variant };
                canvas.rounded_rect(x, y, w, h, 10.0, bg);
                canvas.text(&self.ui.fonts, text, x + w / 2.0, y + h / 2.0, 13.0, Weight::Medium, Align::Center, fg);
            }
            let buffer = MemoryRenderBuffer::from_slice(canvas.pixmap.data(), Fourcc::Abgr8888, px, 1, smithay::utils::Transform::Normal, None);
            self.screenshot.toolbar_cache = Some((key, buffer));
        }
        let buffer = &self.screenshot.toolbar_cache.as_ref().unwrap().1;
        // Scale-1 memory buffers contain physical pixels. The default source
        // would crop to logical size, stretching only half the toolbar at 2x.
        let src = Rectangle::from_size((px.0 as f64, px.1 as f64).into());
        if let Ok(element) = MemoryRenderBufferRenderElement::from_buffer(self.backend.renderer(), (bar.loc - geo.loc).to_f64().to_physical(scale), buffer, None, Some(src), Some(bar.size), Kind::Unspecified) {
            out.insert(0, LumenElement::Memory(element));
        }
        out
    }
}

/// Opt-in GPU regression exercise, confined to a nested compositor. It uses the
/// same selection and button routing as real input and leaves PNGs for inspection.
pub fn install_test(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_)) { return; }
    let Some(dir) = std::env::var_os("LUMEN_TEST_CAPTURE_DIR").map(PathBuf::from) else { return; };
    use smithay::reexports::calloop::timer::{Timer, TimeoutAction};
    let _ = state.loop_handle.insert_source(Timer::from_duration(std::time::Duration::from_secs(4)), move |_, _, state| {
        let result = capture_smoke_test(state, &dir);
        let status = match result { Ok(()) => "passed".to_owned(), Err(err) => format!("failed: {err}") };
        tracing::info!(%status, "native screenshot regression");
        let _ = std::fs::write(dir.join("result"), status);
        state.loop_signal.stop();
        TimeoutAction::Drop
    });
}

fn capture_smoke_test(state: &mut Lumen, dir: &Path) -> Result<(), String> {
    use smithay::utils::Transform;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let output = state.outputs.first().cloned().ok_or("no output")?;
    let time = InputTime::from_millis(4000);
    let check = |condition: bool, message: &str| -> Result<(), String> { if condition { Ok(()) } else { Err(message.into()) } };
    let load = |path: &Path| image::open(path).map(|i| i.to_rgba8()).map_err(|e| e.to_string());
    let initial_scale = output.current_scale();
    let initial_transform = output.current_transform();
    let initial_origin = state.output_geometry(&output).ok_or("no geometry")?.loc;
    let scene = crate::render::output_elements(state, &output);
    let display_size = initial_transform.transform_size(output.current_mode().ok_or("no mode")?.size);
    crate::backend::screenshot_elements(state.backend.renderer(), display_size, initial_scale.fractional_scale(), &scene.elements)?
        .save(dir.join("app-ui.png")).map_err(|e| e.to_string())?;
    let mut icon = lumen_ui::canvas::Canvas::new(128.0, 128.0, 2.0);
    icon.rounded_rect(0.0, 0.0, 128.0, 128.0, 0.0, lumen_ui::Color::rgba(1.0, 1.0, 1.0, 1.0));
    icon.symbol(lumen_ui::canvas::Symbol::Restart, 64.0, 64.0, 104.0, lumen_ui::Color::rgba(0.0, 0.0, 0.0, 1.0));
    icon.pixmap.save_png(dir.join("restart-icon.png")).map_err(|e| e.to_string())?;
    // Different scales and nonzero origins catch accidental logical-pixel crops
    // and untransformed scanout sizes. Run in one callback before restoring.
    for (label, scale, transform, origin) in [
        ("normal", 1.0, Transform::Normal, (0, 0)),
        ("fractional", 1.25, Transform::Normal, (-800, 120)),
        ("portrait", 2.0, Transform::_90, (400, -200)),
    ] {
        output.change_current_state(None, Some(transform), Some(smithay::output::Scale::Fractional(scale)), None);
        for space in &mut state.workspaces { space.map_output(&output, origin); }
        let full = dir.join(format!("{label}-full.png"));
        crate::backend::screenshot_to(state, &output, &full)?;
        let full = load(&full)?;
        let oriented = transform.transform_size(output.current_mode().ok_or("no mode")?.size);
        check(full.dimensions() == (oriented.w as u32, oriented.h as u32), "full image has wrong transformed dimensions")?;
        let area = dir.join(format!("{label}-area.png"));
        state.start_screenshot(&area, "selection")?;
        let a = Point::from((origin.0 as f64 + 13.0, origin.1 as f64 + 17.0));
        let b = a + Point::from((101.0, 61.0));
        state.screenshot_motion(b, time);
        state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
        state.screenshot_motion(a, time);
        let overlay = state.screenshot_overlay(&output);
        use smithay::backend::renderer::element::Element;
        let toolbar = overlay.iter().find_map(|element| match element { LumenElement::Memory(e) => Some(e), _ => None }).ok_or("toolbar is missing")?;
        let bar = toolbar_rect(state.output_geometry(&output).ok_or("no output geometry")?);
        check(toolbar.src().size.w == (bar.size.w as f64 * scale).round(), "toolbar source was cropped at HiDPI scale")?;
        check(toolbar.src().size.h == (bar.size.h as f64 * scale).round(), "toolbar height was cropped at HiDPI scale")?;
        state.dispatch_pointer_button(0x110, ButtonState::Released, time);
        check(state.screenshot_active() && !area.exists(), "crop saved before confirmation")?;
        let scene = crate::render::output_elements(state, &output);
        crate::backend::screenshot_elements(state.backend.renderer(), oriented, scale, &scene.elements)?
            .save(dir.join(format!("{label}-selection-ui.png"))).map_err(|e| e.to_string())?;
        state.screenshot_key(28, Keysym::Return, KeyState::Pressed);
        state.suppressed_keys.retain(|k| *k != 28);
        check(!state.screenshot_active(), "selection remained active after confirmation")?;
        let actual = load(&area)?;
        let (left, top) = ((13.0 * scale).floor() as u32, (17.0 * scale).floor() as u32);
        let (right, bottom) = ((114.0 * scale).ceil() as u32, (78.0 * scale).ceil() as u32);
        let expected = image::imageops::crop_imm(&full, left, top, right - left, bottom - top).to_image();
        check(actual == expected, "selection pixels differ from the full image crop (overlay, orientation or crop error)")?;
    }
    output.change_current_state(None, Some(initial_transform), Some(initial_scale), None);
    for space in &mut state.workspaces { space.map_output(&output, initial_origin); }
    let adjusted = dir.join("adjusted.png");
    state.start_screenshot(&adjusted, "selection")?;
    let at = |x: f64, y: f64| initial_origin.to_f64() + Point::from((x, y));
    state.screenshot_motion(at(100.0, 100.0), time);
    state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
    state.screenshot_motion(at(300.0, 200.0), time);
    state.dispatch_pointer_button(0x110, ButtonState::Released, time);
    state.screenshot_motion(at(200.0, 150.0), time);
    state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
    state.screenshot_motion(at(220.0, 160.0), time);
    state.dispatch_pointer_button(0x110, ButtonState::Released, time);
    check(state.screenshot.selection.as_ref().and_then(|s| s.area) == Some(Rectangle::new(initial_origin + Point::from((120, 110)), (200, 100).into())), "moving the crop changed its size")?;
    state.screenshot_motion(at(320.0, 210.0), time);
    state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
    state.screenshot_motion(at(340.0, 230.0), time);
    state.dispatch_pointer_button(0x110, ButtonState::Released, time);
    check(state.screenshot.selection.as_ref().and_then(|s| s.area).is_some_and(|r| r.size == (220, 120).into()), "crop handle resize failed")?;
    let bar = toolbar_rect(state.output_geometry(&output).ok_or("no geometry")?);
    let capture = toolbar_button(bar, CaptureAction::Capture);
    state.screenshot_motion((capture.loc + Point::from((10, 10))).to_f64(), time);
    state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
    state.dispatch_pointer_button(0x110, ButtonState::Released, time);
    check(!state.screenshot_active() && adjusted.exists(), "Capture button did not save the adjusted crop")?;
    let cancelled = dir.join("cancelled.png");
    state.start_screenshot(&cancelled, "selection")?;
    check(state.screenshot_key(9, Keysym::Escape, KeyState::Pressed), "Escape was not intercepted")?;
    check(!state.screenshot_active() && !cancelled.exists(), "Escape created an image")?;
    state.suppressed_keys.retain(|k| *k != 9);
    state.start_screenshot(&cancelled, "selection")?;
    state.screenshot_key(28, Keysym::Return, KeyState::Pressed);
    check(state.screenshot_active() && !cancelled.exists(), "empty selection could be confirmed")?;
    state.suppressed_keys.retain(|k| *k != 28);
    let bar = toolbar_rect(state.output_geometry(&output).ok_or("no output geometry")?);
    let button = toolbar_button(bar, CaptureAction::Cancel);
    state.screenshot_motion((button.loc + Point::from((10, 10))).to_f64(), time);
    state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
    state.dispatch_pointer_button(0x110, ButtonState::Released, time);
    check(!state.screenshot_active() && !cancelled.exists(), "Cancel toolbar action did not cancel")?;
    state.start_screenshot(&cancelled, "window")?;
    state.dispatch_pointer_button(0x111, ButtonState::Pressed, time);
    check(!state.screenshot_active() && !cancelled.exists(), "right click did not cancel")?;
    check(state.screenshot_button(0x111, ButtonState::Released), "cancel button release leaked to client")?;
    let window = state.space().elements().rev().find(|w| !is_tool(w) && crate::shell::is_managed(w)).cloned().ok_or("launch a native app for the window capture regression")?;
    let frame = state.frame_rect(&window).ok_or("window has no frame")?;
    let window_path = dir.join("window.png");
    state.start_screenshot(&window_path, "window")?;
    state.screenshot_motion(frame.loc.to_f64() + Point::from((frame.size.w as f64 / 2.0, frame.size.h as f64 / 2.0)), time);
    state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
    state.dispatch_pointer_button(0x110, ButtonState::Released, time);
    check(!window_path.exists(), "window capture saved before confirmation")?;
    state.screenshot_key(28, Keysym::Return, KeyState::Pressed);
    state.suppressed_keys.retain(|k| *k != 28);
    let img = load(&window_path)?;
    let scale = state.output_for_window(&window).ok_or("window has no output")?.current_scale().fractional_scale();
    let expected = frame.size.to_f64().to_physical(scale).to_i32_round::<i32>();
    check(img.dimensions() == (expected.w as u32, expected.h as u32), "window image is not cropped to its frame")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_in_all_directions_and_fractional_positions() {
        let expected = Rectangle::new((-11, 20).into(), (111, 61).into());
        assert_eq!(drag_rect((-10.5, 20.25).into(), (100.0, 80.5).into()), Some(expected));
        assert_eq!(drag_rect((100.0, 80.5).into(), (-10.5, 20.25).into()), Some(expected));
        assert_eq!(drag_rect((-10.5, 80.5).into(), (100.0, 20.25).into()), Some(expected));
        assert_eq!(drag_rect((4.0, 4.0).into(), (4.0, 20.0).into()), None);
    }
    #[test]
    fn request_channels_do_not_alias() {
        assert_ne!(request_path(OsStr::new("wayland-0")), request_path(OsStr::new("wayland-1")));
        assert_ne!(request_path(OsStr::new("wayland:a")), request_path(OsStr::new("wayland_a")));
        assert_eq!(request_path(OsStr::new("/run/user/1000/wayland-1")), request_path(OsStr::new("wayland-1")));
    }
    #[test]
    fn crop_handle_tolerance_and_adjustments() {
        let rect = Rectangle::new((100, 100).into(), (200, 100).into());
        assert_eq!(crop_edges(rect, (92.0, 95.0).into()), 1 | 4);
        assert_eq!(crop_edges(rect, (80.0, 95.0).into()), 0);
        assert_eq!(crop_edges(rect, (200.0, 150.0).into()), 0);
        assert_eq!(crop_edges(Rectangle::new((100, 100).into(), (10, 10).into()), (110.0, 110.0).into()), 2 | 8);
        assert_eq!(edit_crop(rect, 0, (10, -15).into()), Rectangle::new((110, 85).into(), rect.size));
        assert_eq!(edit_crop(rect, 1 | 4, (-20, -30).into()), Rectangle::new((80, 70).into(), (220, 130).into()));
        assert_eq!(edit_crop(rect, 1, (250, 0).into()).size.w, 1);
    }
    #[test]
    fn toolbar_is_inside_offset_output_and_buttons_do_not_overlap() {
        let geo = Rectangle::new((-800, 200).into(), (800, 600).into());
        let bar = toolbar_rect(geo);
        assert!(geo.contains_rect(bar));
        let cancel = toolbar_button(bar, CaptureAction::Cancel);
        let capture = toolbar_button(bar, CaptureAction::Capture);
        assert!(bar.contains_rect(cancel));
        assert!(bar.contains_rect(capture));
        assert!(!cancel.overlaps(capture));
    }
}
