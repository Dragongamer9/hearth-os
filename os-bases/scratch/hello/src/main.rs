//! hearth-hello: the first window in Hearth from scratch. A Wayland app in Rust (smithay-client-toolkit, drawing into
//! shared memory) that Firehold shows on the screen. Prints HELLO-SHOWN once its first picture is up.
//!
//!   hearth-hello [FONT.ttf]
//!
//! Shows Hearth's mark (the fireplace with its flame) from /usr/share/hearth/hearth-logo.png.

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_output, delegate_registry, delegate_shm, delegate_xdg_shell, delegate_xdg_window,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        xdg::{
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
            XdgShell,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_shm, wl_surface},
    Connection, QueueHandle,
};

struct App {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    window: Window,
    font: Option<fontdue::Font>,
    /// Hearth's mark: width, height, RGBA.
    logo: Option<(u32, u32, Vec<u8>)>,
    size: (u32, u32),
    shown: bool,
    exit: bool,
}

fn main() {
    let conn = Connection::connect_to_env().expect("no Wayland compositor to talk to (WAYLAND_DISPLAY)");
    let (globals, mut queue) = registry_queue_init(&conn).expect("the compositor's list of parts");
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let xdg = XdgShell::bind(&globals, &qh).expect("xdg_wm_base");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let window = xdg.create_window(compositor.create_surface(&qh), WindowDecorations::RequestServer, &qh);
    window.set_title("Hearth from scratch");
    window.set_app_id("fun.hearthos.hello");
    window.set_min_size(Some((320, 200)));
    window.commit();
    let font_path = std::env::args().nth(1).unwrap_or_else(|| "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into());
    let font = std::fs::read(&font_path)
        .ok()
        .and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok());
    let size = (720, 420);
    let pool = SlotPool::new((size.0 * size.1 * 4) as usize, &shm).expect("shared memory");
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        shm,
        pool,
        window,
        font,
        logo: load_logo("/usr/share/hearth/hearth-logo.png"),
        size,
        shown: false,
        exit: false,
    };
    while !app.exit {
        if queue.blocking_dispatch(&mut app).is_err() {
            break;
        }
    }
}

impl App {
    fn draw(&mut self) {
        let (w, h) = self.size;
        let stride = w as i32 * 4;
        let Ok((buffer, canvas)) = self.pool.create_buffer(w as i32, h as i32, stride, wl_shm::Format::Argb8888) else {
            return;
        };
        // A warm gradient, Hearth's mark in the middle and the words under it.
        for y in 0..h {
            for x in 0..w {
                let t = y as f32 / h as f32;
                let c = [(28.0 + 30.0 * t) as u8, (22.0 + 10.0 * t) as u8, (20.0 + 6.0 * t) as u8];
                let i = ((y * w + x) * 4) as usize;
                canvas[i..i + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
            }
        }
        if let Some((lw, lh, px)) = &self.logo {
            let (ox, oy) = ((w as i32 - *lw as i32) / 2, (h as f32 * 0.36) as i32 - *lh as i32 / 2);
            for ly in 0..*lh {
                for lx in 0..*lw {
                    let (x, y) = (ox + lx as i32, oy + ly as i32);
                    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                        continue;
                    }
                    let s = ((ly * lw + lx) * 4) as usize;
                    let a = px[s + 3] as u32;
                    let i = ((y as u32 * w + x as u32) * 4) as usize;
                    // RGBA onto BGRA
                    for (k, from) in [(0usize, 2usize), (1, 1), (2, 0)] {
                        canvas[i + k] = ((canvas[i + k] as u32 * (255 - a) + px[s + from] as u32 * a) / 255) as u8;
                    }
                }
            }
        }
        if let Some(font) = &self.font {
            for (line, px, y0) in [("Hello from Hearth", 34.0, h as f32 * 0.72), ("built from source, in Rust, on Firehold", 18.0, h as f32 * 0.84)] {
                let glyphs: Vec<_> = line.chars().map(|ch| font.rasterize(ch, px)).collect();
                let width: f32 = glyphs.iter().map(|(m, _)| m.advance_width).sum();
                let mut pen = (w as f32 - width) / 2.0;
                for (m, bits) in glyphs {
                    let gx = (pen + m.xmin as f32) as i32;
                    let gy = (y0 - m.height as f32 - m.ymin as f32) as i32;
                    for row in 0..m.height {
                        for col in 0..m.width {
                            let (x, y) = (gx + col as i32, gy + row as i32);
                            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                                continue;
                            }
                            let a = bits[row * m.width + col] as u32;
                            let i = ((y as u32 * w + x as u32) * 4) as usize;
                            for k in 0..3 {
                                canvas[i + k] = ((canvas[i + k] as u32 * (255 - a) + 245 * a) / 255) as u8;
                            }
                        }
                    }
                    pen += m.advance_width;
                }
            }
        }
        let surface = self.window.wl_surface();
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffer.attach_to(surface).is_err() {
            return;
        }
        self.window.commit();
        if !self.shown {
            self.shown = true;
            println!("HELLO-SHOWN {w}x{h}");
        }
    }
}

/// Reads a PNG as RGBA (Hearth's mark has alpha).
fn load_logo(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.exit = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, configure: WindowConfigure, _: u32) {
        if let (Some(w), Some(h)) = configure.new_size {
            self.size = (w.get(), h.get());
        }
        self.draw();
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_xdg_shell!(App);
delegate_xdg_window!(App);
delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}
