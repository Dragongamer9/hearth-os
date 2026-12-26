//! Key and button names and their kernel numbers (linux/input-event-codes.h).

#[rustfmt::skip]
const KEYS: &[(&str, u16)] = &[
    ("KEY_ESC", 1), ("KEY_1", 2), ("KEY_2", 3), ("KEY_3", 4), ("KEY_4", 5), ("KEY_5", 6), ("KEY_6", 7), ("KEY_7", 8), ("KEY_8", 9),
    ("KEY_9", 10), ("KEY_0", 11), ("KEY_MINUS", 12), ("KEY_EQUAL", 13), ("KEY_BACKSPACE", 14), ("KEY_TAB", 15), ("KEY_Q", 16),
    ("KEY_W", 17), ("KEY_E", 18), ("KEY_R", 19), ("KEY_T", 20), ("KEY_Y", 21), ("KEY_U", 22), ("KEY_I", 23), ("KEY_O", 24),
    ("KEY_P", 25), ("KEY_LEFTBRACE", 26), ("KEY_RIGHTBRACE", 27), ("KEY_ENTER", 28), ("KEY_LEFTCTRL", 29), ("KEY_A", 30),
    ("KEY_S", 31), ("KEY_D", 32), ("KEY_F", 33), ("KEY_G", 34), ("KEY_H", 35), ("KEY_J", 36), ("KEY_K", 37), ("KEY_L", 38),
    ("KEY_SEMICOLON", 39), ("KEY_APOSTROPHE", 40), ("KEY_GRAVE", 41), ("KEY_LEFTSHIFT", 42), ("KEY_BACKSLASH", 43), ("KEY_Z", 44),
    ("KEY_X", 45), ("KEY_C", 46), ("KEY_V", 47), ("KEY_B", 48), ("KEY_N", 49), ("KEY_M", 50), ("KEY_COMMA", 51), ("KEY_DOT", 52),
    ("KEY_SLASH", 53), ("KEY_RIGHTSHIFT", 54), ("KEY_LEFTALT", 56), ("KEY_SPACE", 57), ("KEY_F1", 59), ("KEY_F2", 60),
    ("KEY_F3", 61), ("KEY_F4", 62), ("KEY_F5", 63), ("KEY_F6", 64), ("KEY_F7", 65), ("KEY_F8", 66), ("KEY_F9", 67), ("KEY_F10", 68),
    ("KEY_F11", 87), ("KEY_F12", 88), ("KEY_RIGHTCTRL", 97), ("KEY_RIGHTALT", 100), ("KEY_HOME", 102), ("KEY_UP", 103),
    ("KEY_PAGEUP", 104), ("KEY_LEFT", 105), ("KEY_RIGHT", 106), ("KEY_END", 107), ("KEY_DOWN", 108), ("KEY_PAGEDOWN", 109),
    ("KEY_LEFTMETA", 125), ("KEY_COMPOSE", 127),
    ("BTN_LEFT", 0x110), ("BTN_RIGHT", 0x111), ("BTN_MIDDLE", 0x112),
];

/// More that a controller layout can press (hearth-input).
#[rustfmt::skip]
const MORE: &[(&str, u16)] = &[
    ("KEY_KPASTERISK", 55), ("KEY_CAPSLOCK", 58), ("KEY_NUMLOCK", 69), ("KEY_SCROLLLOCK", 70), ("KEY_KP7", 71), ("KEY_KP8", 72), ("KEY_KP9", 73),
    ("KEY_KPMINUS", 74), ("KEY_KP4", 75), ("KEY_KP5", 76), ("KEY_KP6", 77), ("KEY_KPPLUS", 78), ("KEY_KP1", 79), ("KEY_KP2", 80), ("KEY_KP3", 81),
    ("KEY_KP0", 82), ("KEY_KPDOT", 83), ("KEY_102ND", 86), ("KEY_KPENTER", 96), ("KEY_KPSLASH", 98), ("KEY_SYSRQ", 99), ("KEY_INSERT", 110),
    ("KEY_DELETE", 111), ("KEY_PAUSE", 119), ("BTN_SIDE", 0x113), ("BTN_EXTRA", 0x114),
];

pub fn code(name: &str) -> Option<u16> { KEYS.iter().chain(MORE).find(|k| k.0 == name).map(|k| k.1) }

/// Every key of hearth-pad's keyboard: the first list above, without the mouse's buttons.
pub fn all() -> impl Iterator<Item = u16> { KEYS.iter().map(|k| k.1).filter(|c| *c < 0x100) }

/// What a US keyboard presses for a character: the key, and whether with Shift.
pub fn of_char(c: char) -> Option<(&'static str, bool)> {
    const SHIFTED: &str = "~!@#$%^&*()_+{}|:\"<>?";
    const PLAIN: &str = "`1234567890-=[]\\;',./";
    if let Some(i) = SHIFTED.chars().position(|s| s == c) { return Some((of_char(PLAIN.chars().nth(i)?)?.0, true)); }
    let name = match c {
        '`' => "KEY_GRAVE", '-' => "KEY_MINUS", '=' => "KEY_EQUAL", '[' => "KEY_LEFTBRACE", ']' => "KEY_RIGHTBRACE", '\\' => "KEY_BACKSLASH",
        ';' => "KEY_SEMICOLON", '\'' => "KEY_APOSTROPHE", ',' => "KEY_COMMA", '.' => "KEY_DOT", '/' => "KEY_SLASH", ' ' => "KEY_SPACE",
        c if c.is_ascii_alphanumeric() => {
            let want = c.to_ascii_uppercase();
            KEYS.iter().find(|k| k.0.len() == 5 && k.0.starts_with("KEY_") && k.0.ends_with(want))?.0
        }
        _ => return None,
    };
    Some((name, c.is_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn characters() {
        assert_eq!(of_char('a'), Some(("KEY_A", false)));
        assert_eq!(of_char('A'), Some(("KEY_A", true)));
        assert_eq!(of_char('7'), Some(("KEY_7", false)));
        assert_eq!(of_char('?'), Some(("KEY_SLASH", true)));
        assert_eq!(of_char('"'), Some(("KEY_APOSTROPHE", true)));
        assert_eq!(of_char('é'), None);
        assert_eq!((' '..='~').filter(|c| of_char(*c).is_none()).count(), 0);
    }
}
