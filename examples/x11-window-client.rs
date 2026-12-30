//! Private nested fixture for scaled popups, modal close requests and CSD clicks.
use std::{error::Error, time::Duration};
use smithay::reexports::x11rb::{self, connection::Connection, protocol::{Event, xproto::*}, wrapper::ConnectionExt as _};
fn main() -> Result<(), Box<dyn Error>> {
    assert!(std::env::var_os("LUMEN_TEST_X11_WINDOWS").is_some());
    let (conn, screen) = x11rb::connect(None)?;
    let root = &conn.setup().roots[screen];
    let atom = |name: &str| -> Result<u32, Box<dyn Error>> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let protocols = atom("WM_PROTOCOLS")?;
    let delete = atom("WM_DELETE_WINDOW")?;
    let main = conn.generate_id()?;
    let dialog = conn.generate_id()?;
    let popup = conn.generate_id()?;
    for (window, name, x, y, w, h, redirect) in [
        (main, "geometry-fixture", 0, 0, 700, 450, false),
        (dialog, "dialog-fixture", 0, 0, 240, 140, false),
        (popup, "popup-fixture", 320, 180, 120, 100, true),
    ] {
        conn.create_window(root.root_depth, window, root.root, x, y, w, h, 0, WindowClass::INPUT_OUTPUT, 0,
            &CreateWindowAux::new().background_pixel(0x245080).override_redirect(u32::from(redirect))
                .event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::EXPOSURE | EventMask::BUTTON_PRESS))?;
        conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, name.as_bytes())?;
        conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, format!("{name}\0steam\0").as_bytes())?;
        conn.change_property32(PropMode::REPLACE, window, protocols, AtomEnum::ATOM, &[delete])?;
    }
    // Native Steam games need not identify themselves as steam_app_<id>.
    conn.change_property8(PropMode::REPLACE, main, AtomEnum::WM_CLASS, AtomEnum::STRING, b"geometry-fixture\0Arctic Eggs\0")?;
    let game_id = std::env::var("LUMEN_TEST_STEAM_ID").ok().and_then(|s| s.parse::<u32>().ok()).unwrap_or(4294967);
    conn.change_property32(PropMode::REPLACE, main, atom("STEAM_GAME")?, AtomEnum::CARDINAL, &[game_id])?;
    let mut icon = vec![32, 32]; icon.extend([0xff12ab34; 32 * 32]);
    conn.change_property32(PropMode::REPLACE, main, atom("_NET_WM_ICON")?, AtomEnum::CARDINAL, &icon)?;
    conn.change_property32(PropMode::REPLACE, main, atom("_MOTIF_WM_HINTS")?, atom("_MOTIF_WM_HINTS")?, &[2, 0, 0, 0, 0])?;
    conn.change_property32(PropMode::REPLACE, main, atom("_GTK_FRAME_EXTENTS")?, AtomEnum::CARDINAL, &[14, 18, 22, 26])?;
    conn.change_property32(PropMode::REPLACE, dialog, AtomEnum::WM_TRANSIENT_FOR, AtomEnum::WINDOW, &[main])?;
    conn.change_property32(PropMode::REPLACE, dialog, atom("_NET_WM_STATE")?, AtomEnum::ATOM, &[atom("_NET_WM_STATE_MODAL")?])?;
    for window in [main, dialog, popup] { conn.map_window(window)?; }
    conn.flush()?;
    let mut size = (700, 450);
    loop {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::ConfigureNotify(e) if e.window == main => size = (e.width, e.height),
                Event::ClientMessage(e) if e.window == dialog && e.type_ == protocols && e.data.as_data32()[0] == delete => {
                    conn.destroy_window(dialog)?;
                    conn.flush()?;
                }
                Event::ButtonPress(e) if e.event == main => {
                    let ok = (i32::from(e.event_x) - (i32::from(size.0) - 40)).abs() <= 3
                        && (i32::from(e.event_y) - 40).abs() <= 3;
                    std::fs::write(std::env::var("LUMEN_X11_CLICK_RESULT")?, if ok { "passed" } else { "failed" })?;
                    eprintln!("X11 CSD click: passed={ok} x={} y={} size={size:?}", e.event_x, e.event_y);
                }
                Event::ButtonPress(e) => eprintln!("other X11 click window={} main={main} x={} y={}", e.event, e.event_x, e.event_y),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}
