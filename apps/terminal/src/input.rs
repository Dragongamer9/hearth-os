//! Keyboard input to terminal byte sequences.

use alacritty_terminal::term::TermMode;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};

/// xterm modifier parameter: 1 + shift + 2·alt + 4·ctrl.
fn mod_param(m: &Modifiers) -> u8 {
    1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.ctrl as u8
}

pub fn key_bytes(event: &KeyEvent, mods: &Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let modp = mod_param(mods);
    let csi = |final_byte: char| -> Vec<u8> {
        if modp > 1 {
            format!("\x1b[1;{modp}{final_byte}").into_bytes()
        } else if app_cursor {
            format!("\x1bO{final_byte}").into_bytes()
        } else {
            format!("\x1b[{final_byte}").into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if modp > 1 {
            format!("\x1b[{n};{modp}~").into_bytes()
        } else {
            format!("\x1b[{n}~").into_bytes()
        }
    };
    let ss3 = |final_byte: char| -> Vec<u8> {
        if modp > 1 {
            format!("\x1b[1;{modp}{final_byte}").into_bytes()
        } else {
            format!("\x1bO{final_byte}").into_bytes()
        }
    };
    let bytes = match event.keysym {
        Keysym::Up => csi('A'),
        Keysym::Down => csi('B'),
        Keysym::Right => csi('C'),
        Keysym::Left => csi('D'),
        Keysym::Home => csi('H'),
        Keysym::End => csi('F'),
        Keysym::Insert => tilde(2),
        Keysym::Delete => tilde(3),
        Keysym::Page_Up => tilde(5),
        Keysym::Page_Down => tilde(6),
        Keysym::F1 => ss3('P'),
        Keysym::F2 => ss3('Q'),
        Keysym::F3 => ss3('R'),
        Keysym::F4 => ss3('S'),
        Keysym::F5 => tilde(15),
        Keysym::F6 => tilde(17),
        Keysym::F7 => tilde(18),
        Keysym::F8 => tilde(19),
        Keysym::F9 => tilde(20),
        Keysym::F10 => tilde(21),
        Keysym::F11 => tilde(23),
        Keysym::F12 => tilde(24),
        Keysym::BackSpace => {
            if mods.ctrl {
                vec![0x08]
            } else if mods.alt {
                vec![0x1b, 0x7f]
            } else {
                vec![0x7f]
            }
        }
        Keysym::Return | Keysym::KP_Enter => {
            if mods.alt { vec![0x1b, b'\r'] } else { vec![b'\r'] }
        }
        Keysym::Tab => vec![b'\t'],
        Keysym::ISO_Left_Tab => b"\x1b[Z".to_vec(),
        Keysym::Escape => vec![0x1b],
        _ => {
            let text = event.utf8.as_deref()?;
            if text.is_empty() {
                return None;
            }
            let mut out = Vec::new();
            if mods.alt {
                out.push(0x1b);
            }
            out.extend_from_slice(text.as_bytes());
            out
        }
    };
    Some(bytes)
}
