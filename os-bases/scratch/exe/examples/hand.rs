//! A mouse and a keyboard for tests: does what it's told, a line at a time. Only for a desktop that lets programs bring their own (sway does).
//! move X Y | by X Y | down | up | click | twice | right | wheel N | key ctrl+s | hold alt | let alt | text words | wait MS

use std::{io::{BufRead, Write}, os::fd::AsFd, time::Duration};

use wayland_client::{delegate_noop, globals::{registry_queue_init, GlobalListContents}, protocol::{wl_registry, wl_seat}, Connection, Dispatch, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1};
use wayland_protocols_wlr::virtual_pointer::v1::client::{zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1};
use xkbcommon::xkb;

struct St;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for St { fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {} }
delegate_noop!(St: ignore wl_seat::WlSeat);
delegate_noop!(St: ZwpVirtualKeyboardManagerV1);
delegate_noop!(St: ZwpVirtualKeyboardV1);
delegate_noop!(St: ZwlrVirtualPointerManagerV1);
delegate_noop!(St: ZwlrVirtualPointerV1);

fn main() {
    let wide: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1280);
    let high: u32 = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(800);
    let c = Connection::connect_to_env().expect("a desktop");
    let (g, mut q) = registry_queue_init::<St>(&c).expect("its list");
    let qh = q.handle();
    let seat: wl_seat::WlSeat = g.bind(&qh, 1..=7, ()).expect("a seat");
    let mouse = g.bind::<ZwlrVirtualPointerManagerV1, _, _>(&qh, 1..=2, ()).expect("virtual mice").create_virtual_pointer(Some(&seat), &qh, ());
    let keys = g.bind::<ZwpVirtualKeyboardManagerV1, _, _>(&qh, 1..=1, ()).expect("virtual keyboards").create_virtual_keyboard(&seat, &qh, ());
    let map = xkb::Keymap::new_from_names(&xkb::Context::new(xkb::CONTEXT_NO_FLAGS), "", "", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS).expect("a keymap");
    let text = map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    let path = std::env::temp_dir().join(format!("hand-{}", std::process::id()));
    let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path).expect("room");
    f.write_all(text.as_bytes()).and_then(|_| f.write_all(&[0])).expect("room");
    keys.keymap(1, f.as_fd(), text.len() as u32 + 1);
    let _ = std::fs::remove_file(path);
    q.roundtrip(&mut St).expect("it answers");
    let t0 = std::time::Instant::now();
    let now = || t0.elapsed().as_millis() as u32;
    let mut held = 0u32;
    let nap = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
    let letter = |c: char| (1..120u32).find_map(|k| (0..2).find(|l| map.key_get_syms_by_level(xkb::Keycode::new(k + 8), 0, *l).first().and_then(|s| s.key_char()) == Some(c)).map(|l| (k, l == 1)));
    let named = |n: &str| match n { "ctrl" => 29, "shift" => 42, "alt" => 56, "enter" => 28, "esc" => 1, "tab" => 15, "space" => 57, "back" => 14, "del" => 111, "left" => 105, "right" => 106, "up" => 103, "down" => 108, "home" => 102, "end" => 107, "pageup" => 104, "pagedown" => 109, "f4" => 62, "f10" => 68, "f1" => 59, _ => n.chars().next().and_then(letter).map_or(0, |k| k.0) };
    let bit = |n: &str| match n { "shift" => 1, "ctrl" => 4, "alt" => 8, _ => 0 };
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let (what, rest) = l.split_once(' ').unwrap_or((&l, ""));
        let n: Vec<i32> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
        let button = |b: u32, down: bool| { mouse.button(now(), b, if down { wayland_client::protocol::wl_pointer::ButtonState::Pressed } else { wayland_client::protocol::wl_pointer::ButtonState::Released }); mouse.frame(); let _ = c.flush(); nap(25); };
        match what {
            "move" if n.len() == 2 => { mouse.motion_absolute(now(), n[0].max(0) as u32, n[1].max(0) as u32, wide, high); mouse.frame(); }
            "by" if n.len() == 2 => { mouse.motion(now(), n[0] as f64, n[1] as f64); mouse.frame(); }
            "down" => button(0x110, true),
            "up" => button(0x110, false),
            "click" => { button(0x110, true); button(0x110, false); }
            "twice" => for _ in 0..2 { button(0x110, true); button(0x110, false); },
            "right" => { button(0x111, true); button(0x111, false); }
            "wheel" => { let by = n.first().copied().unwrap_or(1); mouse.axis_source(wayland_client::protocol::wl_pointer::AxisSource::Wheel); mouse.axis_discrete(now(), wayland_client::protocol::wl_pointer::Axis::VerticalScroll, by as f64 * 15.0, by); mouse.frame(); }
            "hold" => { keys.key(now(), named(rest), 1); held |= bit(rest); keys.modifiers(held, 0, 0, 0); }
            "let" => { keys.key(now(), named(rest), 0); held &= !bit(rest); keys.modifiers(held, 0, 0, 0); }
            "key" => {
                let all: Vec<&str> = rest.split('+').collect();
                for k in &all { keys.key(now(), named(k), 1); held |= bit(k); keys.modifiers(held, 0, 0, 0); let _ = c.flush(); nap(12); }
                for k in all.iter().rev() { keys.key(now(), named(k), 0); held &= !bit(k); keys.modifiers(held, 0, 0, 0); let _ = c.flush(); nap(12); }
            }
            "text" => for x in rest.chars() { let Some((k, up)) = letter(x) else { continue }; if up { keys.modifiers(1, 0, 0, 0); } keys.key(now(), k, 1); keys.key(now(), k, 0); if up { keys.modifiers(0, 0, 0, 0); } let _ = c.flush(); nap(8); },
            "wait" => nap(n.first().copied().unwrap_or(100).max(0) as u64),
            _ => eprintln!("hand: {l}?"),
        }
        let _ = q.roundtrip(&mut St);
        nap(20);
        println!("done");
        let _ = std::io::stdout().flush();
    }
}
