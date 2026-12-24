//! The start-up picture once a desktop's window manager has the screen: behind everything, until what's starting on it says it's
//! up (the login screen, the installer or Mantel), so the screen isn't black while that loads. Its own small window on the
//! background layer; nothing is asked of the keyboard or the mouse.
//!
//!   hearth-splash desktop /run/user/1000/wayland-0

use std::io::Write;
use std::os::fd::{AsFd, FromRawFd};
use std::path::Path;
use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_output::WlOutput, wl_registry, wl_shm, wl_shm_pool::WlShmPool, wl_surface::WlSurface};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1};

/// What's starting says it's there with one of these, beside its Wayland socket.
const UP: [&str; 3] = ["hearth-greeter-ready", "hearth-installer-ready", "hearth-shell-up"];

#[derive(Default)]
struct Behind {
    compositor: Option<WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    shell: Option<ZwlrLayerShellV1>,
    outputs: Vec<WlOutput>,
}

impl Behind {
    fn picture(&self, w: u32, h: u32, qh: &QueueHandle<Self>) -> std::io::Result<WlBuffer> {
        let shm = self.shm.as_ref().ok_or_else(|| std::io::Error::other("no wl_shm"))?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        super::draw(&mut super::Picture { px: &mut px, w: w as usize, h: h as usize, pitch: w as usize * 4 }, &[]);
        let fd = unsafe { libc::memfd_create(c"hearth-splash".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut f = unsafe { std::fs::File::from_raw_fd(fd) };
        f.write_all(&px)?;
        let pool = shm.create_pool(f.as_fd(), px.len() as i32, qh, ());
        Ok(pool.create_buffer(0, w as i32, h as i32, w as i32 * 4, wl_shm::Format::Xrgb8888, qh, ()))
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Behind {
    fn event(me: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = e {
            match interface.as_str() {
                "wl_compositor" => me.compositor = Some(reg.bind(name, version.min(4), qh, ())),
                "wl_shm" => me.shm = Some(reg.bind(name, 1, qh, ())),
                "zwlr_layer_shell_v1" => me.shell = Some(reg.bind(name, version.min(4), qh, ())),
                "wl_output" => me.outputs.push(reg.bind(name, version.min(3), qh, ())),
                _ => {}
            }
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, WlSurface> for Behind {
    fn event(me: &mut Self, layer: &ZwlrLayerSurfaceV1, e: zwlr_layer_surface_v1::Event, surface: &WlSurface, _: &Connection, qh: &QueueHandle<Self>) {
        match e {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if width == 0 || height == 0 || width > 16384 || height > 16384 {
                    return;
                }
                if let Ok(b) = me.picture(width, height, qh) {
                    surface.attach(Some(&b), 0, 0);
                    surface.damage(0, 0, width as i32, height as i32);
                    surface.commit();
                }
            }
            zwlr_layer_surface_v1::Event::Closed => layer.destroy(),
            _ => {}
        }
    }
}

delegate_noop!(Behind: ignore WlCompositor);
delegate_noop!(Behind: ignore wl_shm::WlShm);
delegate_noop!(Behind: ignore WlShmPool);
delegate_noop!(Behind: ignore WlBuffer);
delegate_noop!(Behind: ignore WlSurface);
delegate_noop!(Behind: ignore WlOutput);
delegate_noop!(Behind: ignore ZwlrLayerShellV1);

pub fn behind(socket: &str) -> Result<(), Box<dyn std::error::Error>> {
    let folder = Path::new(socket).parent().ok_or("not a socket")?.to_path_buf();
    // Gone as soon as what's starting is up, and after a minute and a half whatever happens.
    std::thread::spawn(move || {
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(90) && !UP.iter().any(|f| folder.join(f).exists()) {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::process::exit(0);
    });
    let conn = Connection::from_socket(std::os::unix::net::UnixStream::connect(socket)?)?;
    let mut queue = conn.new_event_queue::<Behind>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut me = Behind::default();
    queue.roundtrip(&mut me)?;
    let (Some(compositor), Some(shell)) = (me.compositor.clone(), me.shell.clone()) else { return Err("this window manager has no background layer".into()) };
    for o in me.outputs.clone() {
        let surface = compositor.create_surface(&qh, ());
        let layer = shell.get_layer_surface(&surface, Some(&o), Layer::Background, "hearth-splash".into(), &qh, surface.clone());
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_exclusive_zone(-1);
        surface.commit();
    }
    loop {
        queue.blocking_dispatch(&mut me)?;
    }
}
