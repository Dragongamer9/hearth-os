//! Fullscreen X11 game fixture with real X keyboard/pointer grabs.
use std::{error::Error, time::Duration};
use smithay::reexports::x11rb::{self, connection::Connection, protocol::{Event, xproto::*}, wrapper::ConnectionExt as _};
fn main() -> Result<(), Box<dyn Error>> {
    assert_eq!(std::env::var("LUMEN_TEST_KEYBOARD").as_deref(), Ok("x11"));
    let (conn, screen) = x11rb::connect(None)?;
    let root = &conn.setup().roots[screen];
    let atom = |name: &str| -> Result<u32, Box<dyn Error>> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let mut windows = vec![];
    for title in ["Lumen keyboard desktop", "Lumen keyboard game"] {
        let w = conn.generate_id()?;
        conn.create_window(root.root_depth, w, root.root, 0, 0, 480, 320, 0, WindowClass::INPUT_OUTPUT, 0,
            &CreateWindowAux::new().background_pixel(0x346080).event_mask(EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::KEY_RELEASE | EventMask::FOCUS_CHANGE))?;
        conn.change_property8(PropMode::REPLACE, w, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes())?;
        conn.change_property8(PropMode::REPLACE, w, AtomEnum::WM_CLASS, AtomEnum::STRING, b"keyboard-fixture\0steam_app_fixture\0")?;
        conn.change_property32(PropMode::REPLACE, w, atom("_XWAYLAND_MAY_GRAB_KEYBOARD")?, AtomEnum::CARDINAL, &[1])?;
        if windows.len() == 1 {
            conn.change_property32(PropMode::REPLACE, w, atom("_NET_WM_STATE")?, AtomEnum::ATOM, &[atom("_NET_WM_STATE_FULLSCREEN")?])?;
        }
        conn.map_window(w)?;
        windows.push(w);
    }
    conn.flush()?;
    let mut grabbed = false;
    loop {
        while let Some(e) = conn.poll_for_event()? {
            match e {
                Event::FocusIn(e) => {
                    eprintln!("X11 keyboard fixture enter={} mode={:?}", windows.iter().position(|w| *w == e.event).unwrap_or(99), e.mode);
                    if e.event == windows[1] && !grabbed {
                        let keyboard = conn.grab_keyboard(false, e.event, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)?.reply()?;
                        let pointer = conn.grab_pointer(false, e.event, EventMask::POINTER_MOTION | EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
                            GrabMode::ASYNC, GrabMode::ASYNC, e.event, x11rb::NONE, x11rb::CURRENT_TIME)?.reply()?;
                        eprintln!("X11 keyboard fixture grabs keyboard={:?} pointer={:?}", keyboard.status, pointer.status);
                        grabbed = true;
                    }
                }
                Event::FocusOut(e) => {
                    eprintln!("X11 keyboard fixture leave={} mode={:?}", windows.iter().position(|w| *w == e.event).unwrap_or(99), e.mode);
                    // Model a game relinquishing its X-server grabs on real
                    // focus loss, but not the FocusOut caused by taking a grab.
                    if e.event == windows[1] && e.mode != NotifyMode::GRAB {
                        conn.ungrab_keyboard(x11rb::CURRENT_TIME)?;
                        conn.ungrab_pointer(x11rb::CURRENT_TIME)?;
                        eprintln!("X11 keyboard fixture released capture on focus loss");
                    }
                }
                Event::KeyPress(e) => eprintln!("X11 keyboard fixture key={} pressed focus={}", e.detail, windows.iter().position(|w| *w == e.event).unwrap_or(99)),
                Event::KeyRelease(e) => eprintln!("X11 keyboard fixture key={} released focus={}", e.detail, windows.iter().position(|w| *w == e.event).unwrap_or(99)),
                _ => {}
            }
        }
        conn.flush()?;
        std::thread::sleep(Duration::from_millis(2));
    }
}
