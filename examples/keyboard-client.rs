//! Real Wayland clients for tools/test-keyboard.sh; no host input injection.
use std::{error::Error, fs::File, io::Write, os::fd::AsFd};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, protocol::{wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface}};
use wayland_protocols::{xdg::shell::client::{xdg_wm_base, xdg_surface, xdg_toplevel}, wp::{keyboard_shortcuts_inhibit::zv1::client::{zwp_keyboard_shortcuts_inhibit_manager_v1, zwp_keyboard_shortcuts_inhibitor_v1}, pointer_constraints::zv1::client::{zwp_pointer_constraints_v1, zwp_locked_pointer_v1}}};

#[derive(Default)]
struct App {
    compositor: Option<wl_compositor::WlCompositor>, shm: Option<wl_shm::WlShm>,
    wm: Option<xdg_wm_base::XdgWmBase>, seat: Option<wl_seat::WlSeat>,
    inhibit: Option<zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1>,
    constraints: Option<zwp_pointer_constraints_v1::ZwpPointerConstraintsV1>,
    keyboard: Option<wl_keyboard::WlKeyboard>, pointer: Option<wl_pointer::WlPointer>,
    windows: Vec<(wl_surface::WlSurface, xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel, wl_buffer::WlBuffer)>,
    focused: Option<usize>,
}
impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(s: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            match interface.as_str() {
                "wl_compositor" => s.compositor = Some(registry.bind(name, version.min(4), qh, ())),
                "wl_shm" => s.shm = Some(registry.bind(name, 1, qh, ())),
                "xdg_wm_base" => s.wm = Some(registry.bind(name, 1, qh, ())),
                "wl_seat" => s.seat = Some(registry.bind(name, version.min(7), qh, ())),
                "zwp_keyboard_shortcuts_inhibit_manager_v1" => s.inhibit = Some(registry.bind(name, 1, qh, ())),
                "zwp_pointer_constraints_v1" => s.constraints = Some(registry.bind(name, 1, qh, ())),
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
impl Dispatch<xdg_surface::XdgSurface, usize> for App {
    fn event(s: &mut Self, xdg: &xdg_surface::XdgSurface, e: xdg_surface::Event, index: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_surface::Event::Configure { serial } = e {
            xdg.ack_configure(serial);
            let (surface, _, _, buffer) = &s.windows[*index];
            surface.attach(Some(buffer), 0, 0);
            surface.damage_buffer(0, 0, 480, 320);
            surface.commit();
        }
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(s: &mut Self, seat: &wl_seat::WlSeat, e: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities } = e {
            if let Ok(caps) = capabilities.into_result() {
                if caps.contains(wl_seat::Capability::Keyboard) && s.keyboard.is_none() { s.keyboard = Some(seat.get_keyboard(qh, ())); }
                if caps.contains(wl_seat::Capability::Pointer) && s.pointer.is_none() { s.pointer = Some(seat.get_pointer(qh, ())); }
            }
        }
    }
}
impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(s: &mut Self, _: &wl_keyboard::WlKeyboard, e: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wl_keyboard::Event::Enter { surface, keys, .. } => {
                s.focused = s.windows.iter().position(|w| w.0 == surface);
                eprintln!("keyboard fixture enter={:?} held={keys:?}", s.focused);
            }
            wl_keyboard::Event::Leave { .. } => { eprintln!("keyboard fixture leave={:?}", s.focused); s.focused = None; }
            wl_keyboard::Event::Key { key, state, .. } => eprintln!("keyboard fixture focus={:?} key={key} state={state:?}", s.focused),
            _ => {}
        }
    }
}
impl Dispatch<zwp_locked_pointer_v1::ZwpLockedPointerV1, ()> for App {
    fn event(_: &mut Self, _: &zwp_locked_pointer_v1::ZwpLockedPointerV1, e: zwp_locked_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) { eprintln!("keyboard fixture pointer={e:?}"); }
}
impl Dispatch<zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1, ()> for App {
    fn event(_: &mut Self, _: &zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1, e: zwp_keyboard_shortcuts_inhibitor_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) { eprintln!("keyboard fixture inhibitor={e:?}"); }
}
delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_buffer::WlBuffer);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wl_pointer::WlPointer);
delegate_noop!(App: ignore xdg_toplevel::XdgToplevel);
delegate_noop!(App: ignore zwp_pointer_constraints_v1::ZwpPointerConstraintsV1);
delegate_noop!(App: ignore zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1);

fn main() -> Result<(), Box<dyn Error>> {
    assert!(std::env::var_os("LUMEN_TEST_KEYBOARD").is_some(), "use the private nested keyboard harness");
    let conn = Connection::connect_to_env()?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut app = App::default();
    queue.roundtrip(&mut app)?;
    queue.roundtrip(&mut app)?;
    let path = std::env::temp_dir().join(format!("lumen-keyboard-buffer-{}", std::process::id()));
    let mut file = File::create(&path)?;
    file.write_all(&[0x40, 0x60, 0x90, 0xff].repeat(480 * 320))?;
    let file = std::fs::OpenOptions::new().read(true).write(true).open(&path)?;
    std::fs::remove_file(path)?;
    let pool = app.shm.as_ref().unwrap().create_pool(file.as_fd(), 480 * 320 * 4, &qh, ());
    for (index, title) in ["Lumen keyboard desktop", "Lumen keyboard game"].into_iter().enumerate() {
        let surface = app.compositor.as_ref().unwrap().create_surface(&qh, ());
        let xdg = app.wm.as_ref().unwrap().get_xdg_surface(&surface, &qh, index);
        let top = xdg.get_toplevel(&qh, ());
        top.set_title(title.into());
        let buffer = pool.create_buffer(0, 480, 320, 480 * 4, wl_shm::Format::Argb8888, &qh, ());
        surface.commit();
        app.windows.push((surface, xdg, top, buffer));
    }
    let game = &app.windows[1].0;
    let inhibited = std::env::var("LUMEN_TEST_KEYBOARD").unwrap() == "inhibited";
    let _inhibitor = inhibited.then(|| app.inhibit.as_ref().unwrap().inhibit_shortcuts(game, app.seat.as_ref().unwrap(), &qh, ()));
    let _constraint = app.constraints.as_ref().unwrap().lock_pointer(game, app.pointer.as_ref().unwrap(), None, zwp_pointer_constraints_v1::Lifetime::Persistent, &qh, ());
    loop { queue.blocking_dispatch(&mut app)?; }
}
