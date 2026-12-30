//! Size-obeying native fixture, optionally committing later than the animation.
use std::{error::Error, fs::File, io::Write, os::fd::AsFd, time::Duration};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, protocol::{wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface}};
use wayland_protocols::xdg::shell::client::{xdg_wm_base, xdg_surface, xdg_toplevel};

#[derive(Default)]
struct App {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm: Option<xdg_wm_base::XdgWmBase>,
    surface: Option<wl_surface::WlSurface>,
    buffer: Option<wl_buffer::WlBuffer>,
    size: (i32, i32),
    mapped: bool,
    delay: u64,
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(s: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            match interface.as_str() {
                "wl_compositor" => s.compositor = Some(registry.bind(name, version.min(4), qh, ())),
                "wl_shm" => s.shm = Some(registry.bind(name, 1, qh, ())),
                "xdg_wm_base" => s.wm = Some(registry.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for App {
    fn event(_: &mut Self, wm: &xdg_wm_base::XdgWmBase, e: xdg_wm_base::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_wm_base::Event::Ping { serial } = e { wm.pong(serial); }
    }
}
impl Dispatch<xdg_toplevel::XdgToplevel, ()> for App {
    fn event(s: &mut Self, _: &xdg_toplevel::XdgToplevel, e: xdg_toplevel::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_toplevel::Event::Configure { width, height, .. } = e {
            s.size = (if width > 0 { width } else { 480 }, if height > 0 { height } else { 320 });
        }
    }
}
impl Dispatch<xdg_surface::XdgSurface, ()> for App {
    fn event(s: &mut Self, xdg: &xdg_surface::XdgSurface, e: xdg_surface::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let xdg_surface::Event::Configure { serial } = e {
            if s.mapped { std::thread::sleep(Duration::from_millis(s.delay)); }
            xdg.ack_configure(serial);
            let (w, h) = s.size;
            let path = std::env::temp_dir().join(format!("lumen-anim-buffer-{}", std::process::id()));
            let mut file = File::create(&path).unwrap();
            file.write_all(&[0x40, 0x60, 0x90, 0xff].repeat((w * h) as usize)).unwrap();
            let file = std::fs::OpenOptions::new().read(true).write(true).open(&path).unwrap();
            std::fs::remove_file(path).unwrap();
            let pool = s.shm.as_ref().unwrap().create_pool(file.as_fd(), w * h * 4, qh, ());
            let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
            let surface = s.surface.as_ref().unwrap();
            surface.attach(Some(&buffer), 0, 0);
            surface.damage_buffer(0, 0, w, h);
            surface.commit();
            if let Some(old) = s.buffer.replace(buffer) { old.destroy(); }
            pool.destroy();
            s.mapped = true;
        }
    }
}
delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_buffer::WlBuffer);
delegate_noop!(App: ignore wl_surface::WlSurface);

fn main() -> Result<(), Box<dyn Error>> {
    assert!(std::env::var_os("LUMEN_TEST_ANIM").is_some(), "use tools/test-anim.sh on a private display");
    let conn = Connection::connect_to_env()?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut app = App { delay: std::env::var("LUMEN_ANIM_DELAY_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0), ..App::default() };
    queue.roundtrip(&mut app)?;
    let surface = app.compositor.as_ref().unwrap().create_surface(&qh, ());
    let xdg = app.wm.as_ref().unwrap().get_xdg_surface(&surface, &qh, ());
    let top = xdg.get_toplevel(&qh, ());
    top.set_title("Lumen animation fixture".into());
    surface.commit();
    app.surface = Some(surface);
    loop { queue.blocking_dispatch(&mut app)?; }
}
