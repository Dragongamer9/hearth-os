//! Nested-only X11 resize fixture: delayed repaint, optional XSync and shadows.
//! Run via tools/test-x11-resize.sh inside tools/test-nested.py.
use std::{error::Error, time::{Duration, Instant}};
use smithay::reexports::x11rb::{
    self, connection::Connection,
    protocol::{Event, sync::{ConnectionExt as _, Int64}, xproto::*},
    wrapper::ConnectionExt as _,
};

fn main() -> Result<(), Box<dyn Error>> {
    assert!(std::env::var_os("LUMEN_TEST_RESIZE").is_some(), "run through the nested resize harness");
    let mode = std::env::var("LUMEN_X11_FIXTURE").unwrap_or_default();
    let sync = mode.contains("sync") && !mode.contains("nosync");
    let broken = mode.contains("broken");
    let margins = mode.contains("margins");
    let noisy = mode.contains("noisy");
    let delay = Duration::from_millis(if mode.contains("slow") { 60 } else { 5 });
    let (conn, screen) = x11rb::connect(None)?;
    let root = &conn.setup().roots[screen];
    let window = conn.generate_id()?;
    let gc = conn.generate_id()?;
    let atom = |name: &str| -> Result<u32, Box<dyn Error>> {
        Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    };
    let protocols = atom("WM_PROTOCOLS")?;
    let sync_request = atom("_NET_WM_SYNC_REQUEST")?;
    let counter = conn.generate_id()?;
    conn.create_window(root.root_depth, window, root.root, 0, 0, 700, 450, 0,
        WindowClass::INPUT_OUTPUT, 0,
        &CreateWindowAux::new().background_pixel(0x245080)
            .event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::EXPOSURE))?;
    conn.create_gc(gc, window, &CreateGCAux::new().foreground(0x609030))?;
    conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, b"Lumen X11 resize fixture")?;
    conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"resize-fixture\0steam\0")?;
    if sync {
        conn.sync_initialize(3, 1)?.reply()?;
        conn.sync_create_counter(counter, Int64 { hi: 0, lo: 0 })?;
        conn.change_property32(PropMode::REPLACE, window, protocols, AtomEnum::ATOM, &[sync_request])?;
        conn.change_property32(PropMode::REPLACE, window, atom("_NET_WM_SYNC_REQUEST_COUNTER")?, AtomEnum::CARDINAL, &[counter])?;
    }
    if margins {
        conn.change_property32(PropMode::REPLACE, window, atom("_GTK_FRAME_EXTENTS")?, AtomEnum::CARDINAL, &[7, 9, 11, 13])?;
    }
    conn.map_window(window)?;
    conn.flush()?;
    let mut size = (700, 450);
    let mut deadline = Some(Instant::now());
    let mut sync_value = None;
    let mut configures = 0;
    let mut paints = 0;
    let mut previous_size = size;
    loop {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::ConfigureNotify(event) if event.window == window => {
                    size = (event.width, event.height);
                    if size != previous_size {
                        configures += 1;
                        previous_size = size;
                        eprintln!("X11 fixture configure={configures} size={}x{} sync={sync}", size.0, size.1);
                        // Do not postpone repaint on every motion: emulate a
                        // busy app that renders the latest size each frame.
                        deadline.get_or_insert(Instant::now() + delay);
                        if noisy {
                            // Steam-like client layout request. Compositor must
                            // keep the resize target authoritative.
                            conn.configure_window(window, &ConfigureWindowAux::new().x(0).y(0))?;
                        }
                    }
                }
                Event::ClientMessage(event) if event.type_ == protocols && event.data.as_data32()[0] == sync_request => {
                    let data = event.data.as_data32();
                    sync_value = Some(Int64 { hi: data[3] as i32, lo: data[2] });
                    deadline.get_or_insert(Instant::now() + delay);
                }
                Event::Expose(_) => { deadline.get_or_insert(Instant::now() + delay); }
                _ => {}
            }
        }
        if deadline.is_some_and(|t| Instant::now() >= t) {
            paints += 1;
            conn.change_gc(gc, &ChangeGCAux::new().foreground(if paints % 2 == 0 { 0x609030 } else { 0x3070a0 }))?;
            conn.poly_fill_rectangle(window, gc, &[Rectangle { x: 0, y: 0, width: size.0, height: size.1 }])?;
            if let Some(value) = sync_value.take() && !broken {
                conn.sync_set_counter(counter, value)?;
            }
            conn.flush()?;
            deadline = None;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
