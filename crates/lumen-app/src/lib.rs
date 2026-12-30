//! A minimal application framework for Lumen's own apps: one window, CPU
//! drawing through `lumen_ui::canvas`, keyboard, pointer, clipboard text and a
//! way for background threads to hand results back to the UI.

use std::{
    fs::File,
    io::{Read, Write},
    os::fd::OwnedFd,
    sync::Arc,
    time::Duration,
};

mod editor;
mod scale;
pub use editor::Editor;
pub use scale::{FractionalScaleData, FractionalScaleHandler, SurfaceScale};
pub use lumen_ui::{
    Color,
    canvas::{self, Align, Canvas, Fonts, Symbol, Weight},
    palette::{AppPalette, PaletteWatcher},
};
pub use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    data_device_manager::{
        DataDeviceManagerState, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
    },
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{EventLoop, LoopHandle, PostAction, channel},
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, QueueHandle,
            globals::registry_queue_init,
            protocol::{
                wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource,
                wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
            },
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyboardHandler, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell, XdgSurface,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};

pub use smithay_client_toolkit::seat::pointer::{BTN_LEFT, BTN_MIDDLE, BTN_RIGHT};
use smithay_client_toolkit::{
    reexports::{
        client::{Proxy, protocol::wl_subsurface::WlSubsurface},
        protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    subcompositor::SubcompositorState,
};

/// A small native controls surface over a GPU picture. The root uses a single
/// opaque pixel stretched to the window; input still covers the whole window.
struct ControlsLayer {
    surface: wl_surface::WlSurface,
    subsurface: WlSubsurface,
    viewport: WpViewport,
    pool: SlotPool,
    buffers: Vec<smithay_client_toolkit::shm::slot::Buffer>,
    pixel_size: (i32,i32),
    geometry: (i32,i32,u32,u32),
    window_size: (u32,u32),
    submitted: Option<std::time::Instant>,
    visible: bool,
}

/// User data for protocol objects that send no events we care about.
pub struct NoEvents;

impl<I: Proxy, S> smithay_client_toolkit::dispatch2::Dispatch2<I, S> for NoEvents {
    fn event(&self, _: &mut S, _: &I, _: I::Event, _: &Connection, _: &QueueHandle<S>) {}
}

/// Where the picture layer is shown: a crop of the picture (in picture
/// pixels) stretched over a rect of the window (logical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub src: (f64, f64, f64, f64),
    pub dst: (i32, i32, i32, i32),
    /// Clockwise quarter turns.
    pub rotation: u32,
    /// Below the UI surface (which must then be transparent there) instead of above it.
    pub below: bool,
}

/// A GPU-scaled image layer below the app's UI (via a subsurface and
/// wp_viewporter), so panning, zooming and video frames don't redraw the UI.
struct PictureLayer {
    surface: wl_surface::WlSurface,
    subsurface: WlSubsurface,
    viewport: WpViewport,
    pool: SlotPool,
    buffers: Vec<smithay_client_toolkit::shm::slot::Buffer>,
    size: (u32, u32),
    has_buffer: bool,
    placement: Option<Placement>,
}

#[derive(Debug, Clone, Copy)]
pub enum Pointer {
    Motion { x: f32, y: f32 },
    Press { x: f32, y: f32, button: u32 },
    Release { x: f32, y: f32, button: u32 },
    /// Wheel/touchpad scroll; `discrete` is in wheel notches when available.
    Scroll { x: f32, y: f32, dx: f32, dy: f32, discrete: i32 },
    Leave,
}

/// A job a background thread sends back to run on the UI thread.
pub type Job<A> = Box<dyn FnOnce(&mut A, &mut Ctx<A>) + Send>;

/// What an app can ask of its window while handling an event.
pub struct Ctx<A: 'static> {
    redraw: bool,
    close: bool,
    title: Option<String>,
    copy: Option<String>,
    paste: bool,
    resize: Option<(u32, u32)>,
    fullscreen: Option<bool>,
    picture: Option<(Vec<u8>, u32, u32)>,
    placement: Option<Option<Placement>>,
    visible: Option<bool>,
    sender: channel::Sender<Job<A>>,
    /// The window is hidden (see [`Ctx::hide`]); the app keeps running.
    pub hidden: bool,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub modifiers: Modifiers,
}

impl<A: 'static> Ctx<A> {
    pub fn redraw(&mut self) {
        self.redraw = true;
    }
    pub fn close(&mut self) {
        self.close = true;
    }
    /// Takes the window off screen while the app keeps running, for apps
    /// that live on in the tray. [`Ctx::show`] brings it back.
    pub fn hide(&mut self) {
        self.visible = Some(false);
    }
    pub fn show(&mut self) {
        self.visible = Some(true);
    }
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = Some(title.into());
    }
    pub fn copy_text(&mut self, text: impl Into<String>) {
        self.copy = Some(text.into());
    }
    /// Replaces the picture layer's contents with premultiplied RGBA pixels.
    pub fn set_picture(&mut self, rgba: Vec<u8>, width: u32, height: u32) {
        self.picture = Some((rgba, width, height));
    }

    /// Moves/crops the picture layer; `None` hides it. Cheap: no redraw.
    pub fn place_picture(&mut self, placement: Option<Placement>) {
        self.placement = Some(placement);
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        self.fullscreen = Some(on);
    }

    /// Runs `job` on the UI thread after `delay`.
    pub fn after(&self, delay: Duration, job: impl FnOnce(&mut A, &mut Ctx<A>) + Send + 'static) {
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let _ = sender.send(Box::new(job));
        });
    }

    /// Asks for a new window size; honoured while the window isn't maximized or tiled.
    pub fn request_size(&mut self, w: u32, h: u32) {
        self.resize = Some((w, h));
    }

    /// Requests clipboard text; it arrives through [`App::paste`].
    pub fn request_paste(&mut self) {
        self.paste = true;
    }
    /// A handle background threads use to run code on the UI thread.
    pub fn sender(&self) -> channel::Sender<Job<A>> {
        self.sender.clone()
    }
}

pub trait App: Sized + 'static {
    fn app_id(&self) -> &'static str;
    fn title(&self) -> String;
    fn initial_size(&self) -> (u32, u32);
    /// The first window size, knowing the room the compositor suggests (logical
    /// pixels, when it says) and the output's scale. Runs once, before mapping.
    fn initial_size_within(&self, _bounds: Option<(u32, u32)>, _scale: f32) -> (u32, u32) {
        self.initial_size()
    }
    fn min_size(&self) -> (u32, u32) {
        (320, 240)
    }
    /// Opt into a compact controls subsurface. Draw coordinates are local to
    /// this rectangle; pointer coordinates remain window-relative.
    fn controls_region(&self, _ctx: &Ctx<Self>) -> Option<(i32,i32,u32,u32)> {None}
    /// Hidden compact controls are unmapped without waiting on a callback from
    /// a transparent surface, so revealing them is immediately drawable.
    fn controls_visible(&self, _ctx: &Ctx<Self>) -> bool {true}
    fn draw(&mut self, canvas: &mut Canvas, ctx: &Ctx<Self>);
    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>);
    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>);
    fn paste(&mut self, _text: String, _ctx: &mut Ctx<Self>) {}
    /// Called once after the window is configured.
    fn started(&mut self, _ctx: &mut Ctx<Self>) {}
    /// Called when the window size or scale changes.
    fn resized(&mut self, _ctx: &mut Ctx<Self>) {}
    /// Called when the compositor is ready for another UI frame. Animated apps
    /// can request a redraw here to follow the display cadence without timers.
    fn frame(&mut self, _ctx: &mut Ctx<Self>) {}
    /// Called when the desktop's colours change; the window is redrawn afterwards.
    fn palette_changed(&mut self, _palette: AppPalette) {}
    /// The user asked to close the window. Return false to keep it open, for
    /// example to ask about unsaved work.
    fn close_requested(&mut self, _ctx: &mut Ctx<Self>) -> bool {true}
}

struct Host<A: App> {
    app: A,
    registry: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    use_abgr: bool,
    data_devices: DataDeviceManagerState,
    data_device: Option<DataDevice>,
    copy_source: Option<(CopyPasteSource, String)>,
    pool: SlotPool,
    window: Window,
    loop_handle: LoopHandle<'static, Host<A>>,
    sender: channel::Sender<Job<A>>,
    width: u32,
    height: u32,
    scale: SurfaceScale,
    configured: bool,
    compositor: CompositorState,
    subcompositor: Option<SubcompositorState>,
    viewporter: Option<WpViewporter>,
    picture: Option<PictureLayer>,
    controls_layer: Option<ControlsLayer>,
    /// The compositor dictated our size (maximized, tiled…).
    size_fixed: bool,
    started: bool,
    dirty: bool,
    frame_pending: bool,
    /// Unmapped by [`Ctx::hide`]: nothing is drawn until [`Ctx::show`].
    hidden: bool,
    /// The main surface needs a full frame (it was just shown again).
    remap: bool,
    /// Shown again and waiting for the compositor's new initial configure.
    awaiting_configure: bool,
    /// Kept to make a new toplevel when a hidden window is shown again.
    xdg: XdgShell,
    globals: smithay_client_toolkit::reexports::client::globals::GlobalList,
    /// The last title the app set, sent again when the window is shown.
    title: String,
    exit: bool,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    modifiers: Modifiers,
    last_serial: u32,
}

impl<A: App> Host<A> {
    fn ctx(&self) -> Ctx<A> {
        Ctx {
            redraw: false,
            close: false,
            title: None,
            copy: None,
            paste: false,
            resize: None,
            fullscreen: None,
            picture: None,
            placement: None,
            visible: None,
            sender: self.sender.clone(),
            hidden: self.hidden,
            scale: self.scale.factor() as f32,
            width: self.width as f32,
            height: self.height as f32,
            modifiers: self.modifiers,
        }
    }

    fn apply(&mut self, ctx: Ctx<A>, qh: &QueueHandle<Self>) {
        if ctx.redraw {
            self.dirty = true;
        }
        if ctx.close {
            self.exit = true;
        }
        match ctx.visible {
            Some(false) if !self.hidden => {
                // A null buffer unmaps the toplevel; the next buffer maps it again.
                self.hidden = true;
                let surface = self.window.wl_surface();
                surface.attach(None, 0, 0);
                self.window.commit();
                self.frame_pending = false;
            }
            Some(true) if self.hidden => {
                // A new toplevel, which the compositor places and focuses like
                // any new window; the hidden one is dropped (destroyed).
                self.hidden = false;
                self.remap = true;
                self.awaiting_configure = true;
                self.frame_pending = false;
                self.picture = None;
                self.controls_layer = None;
                let surface = self.compositor.create_surface(qh);
                let window = self.xdg.create_window(surface, WindowDecorations::RequestServer, qh);
                let title = if self.title.is_empty() { self.app.title() } else { self.title.clone() };
                window.set_title(title);
                window.set_app_id(self.app.app_id());
                window.set_min_size(Some(self.app.min_size()));
                let factor = self.scale.factor();
                self.scale = SurfaceScale::bind(&self.globals, window.wl_surface(), qh);
                self.scale.set_preferred(factor);
                window.commit();
                self.window = window;
                self.dirty = true;
            }
            _ => {}
        }
        if let Some(t) = ctx.title {
            self.title = t.clone();
            self.window.set_title(t);
        }
        if let Some(text) = ctx.copy
            && let Some(device) = &self.data_device
        {
            let source = self
                .data_devices
                .create_copy_paste_source(qh, ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"]);
            source.set_selection(device, self.last_serial);
            self.copy_source = Some((source, text));
        }
        if ctx.paste {
            self.read_clipboard();
        }
        if ctx.picture.is_some() || ctx.placement.is_some() {
            self.update_picture(ctx.picture, ctx.placement, qh);
        }
        match ctx.fullscreen {
            Some(true) => self.window.set_fullscreen(None),
            Some(false) => self.window.unset_fullscreen(),
            None => {}
        }
        if let Some((w, h)) = ctx.resize
            && !self.size_fixed
        {
            let (mw, mh) = self.app.min_size();
            self.window.set_min_size(Some((mw, mh)));
            self.width = w.max(mw);
            self.height = h.max(mh);
            self.dirty = true;
        }
    }

    fn with_ctx(&mut self, qh: &QueueHandle<Self>, f: impl FnOnce(&mut A, &mut Ctx<A>)) {
        let mut ctx = self.ctx();
        f(&mut self.app, &mut ctx);
        self.apply(ctx, qh);
    }

    fn update_picture(&mut self, pixels: Option<(Vec<u8>, u32, u32)>, placement: Option<Option<Placement>>, qh: &QueueHandle<Self>) {
        let (Some(sub), Some(viewporter)) = (&self.subcompositor, &self.viewporter) else { return };
        if self.picture.is_none() {
            let (subsurface, surface) = sub.create_subsurface(self.window.wl_surface().clone(), qh);
            subsurface.set_desync();
            // Clicks and drags go through to the window underneath.
            if let Ok(region) = smithay_client_toolkit::compositor::Region::new(&self.compositor) {
                surface.set_input_region(Some(region.wl_region()));
            }
            let viewport = viewporter.get_viewport(&surface, qh, NoEvents);
            let Ok(pool) = SlotPool::new(4 * 1024 * 1024, &self.shm) else { return };
            self.picture = Some(PictureLayer {
                surface,
                subsurface,
                viewport,
                pool,
                buffers: Vec::new(),
                size: (0, 0),
                has_buffer: false,
                placement: None,
            });
        }
        let use_abgr = self.use_abgr;
        let layer = self.picture.as_mut().unwrap();
        let old_size = layer.size;
        let old_placement = layer.placement;
        let mut attached = false;
        if let Some((rgba, w, h)) = pixels {
            let format = if use_abgr { wl_shm::Format::Abgr8888 } else { wl_shm::Format::Argb8888 };
            if layer.size != (w,h) {layer.buffers.clear();}
            let mut available = layer.buffers.iter().position(|buffer|buffer.canvas(&mut layer.pool).is_some());
            if available.is_none() && layer.buffers.len()<3 {
                if let Ok((buffer,_))=layer.pool.create_buffer(w as i32,h as i32,w as i32*4,format) {
                    layer.buffers.push(buffer);available=Some(layer.buffers.len()-1);
                }
            }
            // Never allocate unbounded buffers or wait for a busy compositor.
            if let Some(index)=available {
                let buffer=&layer.buffers[index];
                if let Some(canvas)=buffer.canvas(&mut layer.pool) {
                    let n=canvas.len().min(rgba.len());
                    if use_abgr {canvas[..n].copy_from_slice(&rgba[..n]);}
                    else {for (d,s) in canvas.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {d.copy_from_slice(&[s[2],s[1],s[0],s[3]]);}}
                    attached=buffer.attach_to(&layer.surface).is_ok();
                    if attached {
                        layer.surface.damage_buffer(0,0,w as i32,h as i32);
                        layer.size=(w,h);layer.has_buffer=true;
                    }
                }
            }
        }
        if let Some(p) = placement {
            layer.placement = p;
        }
        let placement_changed=old_placement!=layer.placement || old_size!=layer.size;
        if placement_changed {
        match layer.placement {
            Some(p) if layer.has_buffer && p.dst.2 > 0 && p.dst.3 > 0 => {
                use smithay_client_toolkit::reexports::client::protocol::wl_output::Transform;
                let transform = match p.rotation % 4 {
                    1 => Transform::_90,
                    2 => Transform::_180,
                    3 => Transform::_270,
                    _ => Transform::Normal,
                };
                layer.surface.set_buffer_transform(transform);
                if p.below {
                    layer.subsurface.place_below(self.window.wl_surface());
                } else {
                    layer.subsurface.place_above(self.window.wl_surface());
                }
                // The source must lie inside the (rotated) buffer or the compositor
                // rightly kills us, so clamp away rounding slop.
                let (bw, bh) = if p.rotation % 2 == 1 {
                    (layer.size.1 as f64, layer.size.0 as f64)
                } else {
                    (layer.size.0 as f64, layer.size.1 as f64)
                };
                let (sx, sy, sw, sh) = p.src;
                let sx = sx.clamp(0.0, (bw - 1.0).max(0.0));
                let sy = sy.clamp(0.0, (bh - 1.0).max(0.0));
                let sw = sw.clamp(1.0, bw - sx);
                let sh = sh.clamp(1.0, bh - sy);
                layer.viewport.set_source(sx, sy, sw, sh);
                layer.viewport.set_destination(p.dst.2, p.dst.3);
                layer.subsurface.set_position(p.dst.0, p.dst.1);
            }
            _ => {
                // Shrink to nothing rather than detaching, so showing it again is instant.
                layer.viewport.set_destination(1, 1);
                layer.subsurface.set_position(-10, -10);
            }
        }
        }
        if attached || placement_changed {layer.surface.commit();}
        // Desynchronized video frames need only their own surface commit.
        // Parent commits are required only for geometry/stacking changes.
        if placement_changed {
            if let Some(controls)=&self.controls_layer {controls.subsurface.place_above(&layer.surface);}
            self.window.commit();
        }
    }

    fn read_clipboard(&mut self) {
        let Some(device) = &self.data_device else { return };
        let Some(offer) = device.data().selection_offer() else { return };
        let mime = offer.with_mime_types(|m| {
            ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]
                .iter()
                .find(|w| m.iter().any(|x| x == *w))
                .map(|s| s.to_string())
        });
        let Some(mime) = mime else { return };
        let Ok(pipe) = offer.receive(mime) else { return };
        let mut data = Vec::new();
        let _ = self.loop_handle.insert_source(pipe, move |_, file, host| {
            let mut buf = [0u8; 4096];
            // Safety: the pipe stays open until we return PostAction::Remove.
            match unsafe { file.get_mut() }.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let text = String::from_utf8_lossy(&data).into_owned();
                    let sender = host.sender.clone();
                    let _ = sender.send(Box::new(move |app: &mut A, ctx: &mut Ctx<A>| app.paste(text, ctx)));
                    PostAction::Remove
                }
                Ok(n) => {
                    data.extend_from_slice(&buf[..n]);
                    PostAction::Continue
                }
            }
        });
    }

    fn draw_controls(&mut self, qh:&QueueHandle<Self>, geometry:(i32,i32,u32,u32)) -> bool {
        let began=std::time::Instant::now();
        let (Some(sub),Some(viewporter))=(&self.subcompositor,&self.viewporter) else {return false;};
        if self.controls_layer.is_none() {
            let (subsurface,surface)=sub.create_subsurface(self.window.wl_surface().clone(),qh);
            subsurface.set_desync();
            if let Ok(region)=smithay_client_toolkit::compositor::Region::new(&self.compositor) {surface.set_input_region(Some(region.wl_region()));}
            let viewport=viewporter.get_viewport(&surface,qh,NoEvents);
            let format=if self.use_abgr {wl_shm::Format::Abgr8888}else{wl_shm::Format::Argb8888};
            let Ok((buffer,pixels))=self.pool.create_buffer(1,1,4,format) else{return false;};
            pixels[..4].copy_from_slice(&[0,0,0,255]);
            let _=buffer.attach_to(self.window.wl_surface());
            self.window.wl_surface().set_buffer_scale(1);
            self.window.wl_surface().damage_buffer(0,0,1,1);
            let Ok(pool)=SlotPool::new(4*1024*1024,&self.shm) else{return false;};
            self.controls_layer=Some(ControlsLayer {surface,subsurface,viewport,pool,buffers:Vec::new(),pixel_size:(0,0),geometry:(0,0,0,0),window_size:(0,0),submitted:None,visible:false});
        }
        let ctx=self.ctx();
        let layer=self.controls_layer.as_mut().unwrap();
        let geometry_changed=layer.geometry!=geometry || layer.window_size!=(self.width,self.height);
        if geometry_changed {
            layer.subsurface.set_position(geometry.0,geometry.1);
            if let Some(root)=self.scale.viewport() {root.set_destination(self.width as i32,self.height as i32);}
            layer.viewport.set_destination(geometry.2 as i32,geometry.3 as i32);
            self.window.xdg_surface().set_window_geometry(0,0,self.width as i32,self.height as i32);
            layer.geometry=geometry;layer.window_size=(self.width,self.height);
        }
        if !self.app.controls_visible(&ctx) {
            if layer.visible {
                layer.surface.attach(None,0,0);
                layer.surface.commit();
                layer.visible=false;
                layer.submitted=None;
            }
            if geometry_changed {self.window.commit();}
            self.dirty=false;
            // A hidden surface can have its callbacks throttled indefinitely.
            // Do not let an older callback block the next reveal.
            self.frame_pending=false;
            return true;
        }
        let mut canvas=Canvas::new(geometry.2 as f32,geometry.3 as f32,self.scale.factor() as f32);
        self.app.draw(&mut canvas,&ctx);
        let size=canvas.physical_size();
        let layer=self.controls_layer.as_mut().unwrap();
        if layer.pixel_size!=size {layer.buffers.clear();layer.pixel_size=size;}
        let mut available=layer.buffers.iter().position(|buffer|buffer.canvas(&mut layer.pool).is_some());
        if available.is_none() && layer.buffers.len()<3 {
            let format=if self.use_abgr {wl_shm::Format::Abgr8888}else{wl_shm::Format::Argb8888};
            if let Ok((buffer,_))=layer.pool.create_buffer(size.0,size.1,size.0*4,format) {layer.buffers.push(buffer);available=Some(layer.buffers.len()-1);}
        }
        let Some(index)=available else{return true;};
        let buffer=&layer.buffers[index];
        if let Some(pixels)=buffer.canvas(&mut layer.pool) {
            let source=canvas.pixmap.data();
            if self.use_abgr {pixels.copy_from_slice(source);}
            else {for (dst,src) in pixels.chunks_exact_mut(4).zip(source.chunks_exact(4)) {dst.copy_from_slice(&[src[2],src[1],src[0],src[3]]);}}
        }
        layer.surface.set_buffer_scale(1);
        layer.surface.damage_buffer(0,0,size.0,size.1);
        layer.surface.frame(qh,FrameCallbackData(layer.surface.clone()));
        let _=buffer.attach_to(&layer.surface);
        // Always keep the controls above the picture, including its first frame.
        layer.subsurface.place_above(self.picture.as_ref().map_or(self.window.wl_surface(),|picture|&picture.surface));
        layer.submitted=Some(std::time::Instant::now());
        layer.visible=true;
        layer.surface.commit();
        // Stacking is double-buffered on the parent. Only commit it when the
        // controls geometry changes; picture creation also commits its parent.
        if geometry_changed {self.window.commit();}
        self.dirty=false;self.frame_pending=true;
        if std::env::var_os("LUMEN_PROFILE_CONTROLS").is_some() {eprintln!("controls render: {}x{} cpu_us={}",size.0,size.1,began.elapsed().as_micros());}
        true
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        if !self.configured {
            return;
        }
        if let Some(region)=self.app.controls_region(&self.ctx()).filter(|_| !self.remap) {
            if self.draw_controls(qh,region) {return;}
        }
        let mut canvas = Canvas::new(self.width as f32, self.height as f32, self.scale.factor() as f32);
        let ctx = self.ctx();
        self.app.draw(&mut canvas, &ctx);
        let (pw, ph) = canvas.physical_size();
        let format = if self.use_abgr { wl_shm::Format::Abgr8888 } else { wl_shm::Format::Argb8888 };
        let Ok((buffer, out)) = self.pool.create_buffer(pw, ph, pw * 4, format) else { return };
        let src = canvas.pixmap.data();
        if self.use_abgr {
            out[..src.len()].copy_from_slice(src);
        } else {
            for (d, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
            }
        }
        let surface = self.window.wl_surface();
        self.scale.apply(surface, self.width, self.height);
        surface.damage_buffer(0, 0, pw, ph);
        surface.frame(qh, FrameCallbackData(surface.clone()));
        let _ = buffer.attach_to(surface);
        self.window.commit();
        self.remap = false;
        self.dirty = false;
        self.frame_pending = true;
    }
}

/// The fonts every Lumen app draws with.
pub fn fonts() -> Arc<Fonts> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("lumen/config.toml");
    let family = std::fs::read_to_string(config).ok()
        .and_then(|text| text.parse::<toml::Value>().ok())
        .and_then(|config| config.get("appearance")?.get("font")?.as_str().map(str::to_owned));
    Fonts::load(family.as_deref())
}

pub fn run<A: App>(app: A) {
    let conn = Connection::connect_to_env().expect("this app needs a Wayland session");
    let (globals, queue) = registry_queue_init::<Host<A>>(&conn).expect("registry");
    let qh = queue.handle();
    let mut event_loop: EventLoop<Host<A>> = EventLoop::try_new().expect("event loop");
    WaylandSource::new(conn.clone(), queue).insert(event_loop.handle()).expect("wayland source");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let xdg = XdgShell::bind(&globals, &qh).expect("xdg_shell");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let data_devices = DataDeviceManagerState::bind(&globals, &qh).expect("data device manager");

    let surface = compositor.create_surface(&qh);
    let window = xdg.create_window(surface, WindowDecorations::RequestServer, &qh);
    window.set_title(app.title());
    window.set_app_id(app.app_id());
    window.set_min_size(Some(app.min_size()));
    let scale = SurfaceScale::bind(&globals, window.wl_surface(), &qh);
    // Bound before the commit so the output's scale arrives ahead of the first configure.
    let output_state = OutputState::new(&globals, &qh);
    window.commit();

    let (sender, receiver) = channel::channel::<Job<A>>();
    let qh2 = qh.clone();
    event_loop
        .handle()
        .insert_source(receiver, move |event, _, host: &mut Host<A>| {
            if let channel::Event::Msg(job) = event {
                host.with_ctx(&qh2, job);
            }
        })
        .expect("job channel");

    let (w, h) = app.initial_size();
    let mut host = Host {
        app,
        registry: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state,
        pool: SlotPool::new(1024 * 1024 * 16, &shm).expect("shm pool"),
        use_abgr: shm.formats().contains(&wl_shm::Format::Abgr8888),
        shm,
        data_devices,
        data_device: None,
        copy_source: None,
        window,
        loop_handle: event_loop.handle(),
        sender,
        width: w,
        height: h,
        scale,
        configured: false,
        subcompositor: SubcompositorState::bind(compositor.wl_compositor().clone(), &globals, &qh).ok(),
        compositor,
        viewporter: globals.bind::<WpViewporter, Host<A>, NoEvents>(&qh, 1..=1, NoEvents).ok(),
        picture: None,
        controls_layer: None,
        size_fixed: false,
        started: false,
        dirty: true,
        frame_pending: false,
        hidden: false,
        remap: false,
        awaiting_configure: false,
        xdg,
        globals,
        title: String::new(),
        exit: false,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        last_serial: 0,
    };
    let mut palette = PaletteWatcher::default();

    while !host.exit {
        if event_loop.dispatch(Duration::from_millis(16), &mut host).is_err() {
            break;
        }
        if let Some(err) = conn.protocol_error() {
            eprintln!("{}: Wayland protocol error: {err}", host.app.app_id());
            break;
        }
        if let Some(p) = palette.poll() {
            host.app.palette_changed(p);
            host.dirty = true;
        }
        if host.dirty && !host.frame_pending && !host.hidden && !host.awaiting_configure {
            host.draw(&qh);
        }
    }
}

impl<A: App> CompositorHandler for Host<A> {
    fn scale_factor_changed(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_surface::WlSurface, factor: i32) {
        if self.scale.set_integer(factor) {
            self.dirty = true;
            self.with_ctx(qh, |app, ctx| app.resized(ctx));
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(layer)=self.controls_layer.as_mut().filter(|layer| &layer.surface==surface) {
            if let Some(submitted)=layer.submitted.take() {
                if std::env::var_os("LUMEN_PROFILE_CONTROLS").is_some() {eprintln!("controls callback: delay_us={}",submitted.elapsed().as_micros());}
            }
        }
        self.frame_pending = false;
        self.with_ctx(qh, |app, ctx| app.frame(ctx));
        // Coalesce configure events and process buffer releases before drawing
        // once from the outer dispatch loop.
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl<A: App> FractionalScaleHandler for Host<A> {
    fn preferred_scale(&mut self, qh: &QueueHandle<Self>, factor: f64) {
        if self.scale.set_preferred(factor) {
            self.dirty = true;
            self.with_ctx(qh, |app, ctx| app.resized(ctx));
        }
    }
}

impl<A: App> OutputHandler for Host<A> {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl<A: App> WindowHandler for Host<A> {
    fn request_close(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &Window) {
        let mut close = true;
        self.with_ctx(qh, |app, ctx| close = app.close_requested(ctx));
        if close {
            self.exit = true;
        }
    }
    fn configure(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &Window, configure: WindowConfigure, _: u32) {
        let (w, h) = if self.configured {
            (self.width, self.height)
        } else {
            let output = self.output_state.outputs().next();
            let scale = output.and_then(|o| self.output_state.info(&o)).map_or(1, |i| i.scale_factor.max(1));
            self.app.initial_size_within(configure.suggested_bounds, scale as f32)
        };
        self.awaiting_configure = false;
        self.size_fixed = configure.new_size.0.is_some() && configure.new_size.1.is_some();
        self.width = configure.new_size.0.map(|v| v.get()).unwrap_or(w);
        self.height = configure.new_size.1.map(|v| v.get()).unwrap_or(h);
        self.configured = true;
        self.dirty = true;
        if !self.started {
            self.started = true;
            self.with_ctx(qh, |app, ctx| app.started(ctx));
        }
        self.with_ctx(qh, |app, ctx| app.resized(ctx));
    }
}

impl<A: App> SeatHandler for Host<A> {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.data_device.is_none() {
            self.data_device = Some(self.data_devices.get_data_device(qh, &seat));
        }
    }
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let qh2 = qh.clone();
            self.keyboard = self
                .seat_state
                .get_keyboard_with_repeat(
                    qh,
                    &seat,
                    None,
                    self.loop_handle.clone(),
                    Box::new(move |host: &mut Host<A>, _kb, event| host.with_ctx(&qh2, |app, ctx| app.key(&event, ctx))),
                )
                .ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
        if self.data_device.is_none() {
            self.data_device = Some(self.data_devices.get_data_device(qh, &seat));
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard
            && let Some(k) = self.keyboard.take()
        {
            k.release();
        }
        if capability == Capability::Pointer
            && let Some(p) = self.pointer.take()
        {
            p.release();
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl<A: App> KeyboardHandler for Host<A> {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, serial: u32, _: &[u32], _: &[Keysym]) {
        self.last_serial = serial;
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, serial: u32, event: KeyEvent) {
        self.last_serial = serial;
        self.with_ctx(qh, |app, ctx| app.key(&event, ctx));
    }
    fn repeat_key(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.with_ctx(qh, |app, ctx| app.key(&event, ctx));
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, modifiers: Modifiers, _: RawModifiers, _: u32) {
        self.modifiers = modifiers;
    }
}

impl<A: App> PointerHandler for Host<A> {
    fn pointer_frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            if &event.surface != self.window.wl_surface() {
                continue;
            }
            let (x, y) = (event.position.0 as f32, event.position.1 as f32);
            let input = match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Pointer::Motion { x, y },
                PointerEventKind::Leave { .. } => Pointer::Leave,
                PointerEventKind::Press { button, serial, .. } => {
                    self.last_serial = serial;
                    Pointer::Press { x, y, button }
                }
                PointerEventKind::Release { button, .. } => Pointer::Release { x, y, button },
                PointerEventKind::Axis { horizontal, vertical, .. } => Pointer::Scroll {
                    x,
                    y,
                    dx: horizontal.absolute as f32,
                    dy: vertical.absolute as f32,
                    discrete: vertical.discrete,
                },
            };
            self.with_ctx(qh, |app, ctx| app.pointer(input, ctx));
        }
    }
}

impl<A: App> ShmHandler for Host<A> {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl<A: App> DataDeviceHandler for Host<A> {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64, _: &wl_surface::WlSurface) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}

impl<A: App> DataOfferHandler for Host<A> {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl<A: App> DataSourceHandler for Host<A> {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, _: String, pipe: WritePipe) {
        if let Some((s, text)) = &self.copy_source
            && s.inner() == source
        {
            let _ = File::from(OwnedFd::from(pipe)).write_all(text.as_bytes());
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.copy_source.as_ref().is_some_and(|(s, _)| s.inner() == source) {
            self.copy_source = None;
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

delegate_registry!(@<A: App> Host<A>);

impl<A: App> ProvidesRegistryState for Host<A> {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(@<A: App> Host<A>);
