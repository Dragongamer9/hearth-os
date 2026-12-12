//! Keys: PC Remote Play has always sent Windows virtual-key codes (what Sunshine read); the host presses Linux keys.
//! The Linux numbers are the kernel's input-event-codes.h ones.

/// Linux key codes the host needs (input-event-codes.h).
pub mod linux {
    pub const KEY_ESC: u16 = 1;
    pub const KEY_1: u16 = 2;
    pub const KEY_0: u16 = 11;
    pub const KEY_MINUS: u16 = 12;
    pub const KEY_EQUAL: u16 = 13;
    pub const KEY_BACKSPACE: u16 = 14;
    pub const KEY_TAB: u16 = 15;
    pub const KEY_LEFTBRACE: u16 = 26;
    pub const KEY_RIGHTBRACE: u16 = 27;
    pub const KEY_ENTER: u16 = 28;
    pub const KEY_LEFTCTRL: u16 = 29;
    pub const KEY_SEMICOLON: u16 = 39;
    pub const KEY_APOSTROPHE: u16 = 40;
    pub const KEY_GRAVE: u16 = 41;
    pub const KEY_LEFTSHIFT: u16 = 42;
    pub const KEY_BACKSLASH: u16 = 43;
    pub const KEY_COMMA: u16 = 51;
    pub const KEY_DOT: u16 = 52;
    pub const KEY_SLASH: u16 = 53;
    pub const KEY_RIGHTSHIFT: u16 = 54;
    pub const KEY_LEFTALT: u16 = 56;
    pub const KEY_SPACE: u16 = 57;
    pub const KEY_CAPSLOCK: u16 = 58;
    pub const KEY_F1: u16 = 59;
    pub const KEY_F10: u16 = 68;
    pub const KEY_NUMLOCK: u16 = 69;
    pub const KEY_SCROLLLOCK: u16 = 70;
    pub const KEY_F11: u16 = 87;
    pub const KEY_F12: u16 = 88;
    pub const KEY_RIGHTCTRL: u16 = 97;
    pub const KEY_SYSRQ: u16 = 99;
    pub const KEY_RIGHTALT: u16 = 100;
    pub const KEY_HOME: u16 = 102;
    pub const KEY_UP: u16 = 103;
    pub const KEY_PAGEUP: u16 = 104;
    pub const KEY_LEFT: u16 = 105;
    pub const KEY_RIGHT: u16 = 106;
    pub const KEY_END: u16 = 107;
    pub const KEY_DOWN: u16 = 108;
    pub const KEY_PAGEDOWN: u16 = 109;
    pub const KEY_INSERT: u16 = 110;
    pub const KEY_DELETE: u16 = 111;
    pub const KEY_PAUSE: u16 = 119;
    pub const KEY_LEFTMETA: u16 = 125;
    pub const KEY_RIGHTMETA: u16 = 126;
    pub const KEY_COMPOSE: u16 = 127;
    pub const KEY_F13: u16 = 183;
}

/// The letters' Linux codes, A to Z (they aren't in order on the keyboard).
const LETTERS: [u16; 26] = [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44];

/// A Windows virtual-key code as a Linux key code (None for one with no key here).
pub fn vk_to_linux(vk: i16) -> Option<u16> {
    use linux::*;
    let vk = vk as i32;
    Some(match vk {
        0x41..=0x5A => LETTERS[(vk - 0x41) as usize],
        0x31..=0x39 => KEY_1 + (vk - 0x31) as u16,
        0x30 => KEY_0,
        0x70..=0x79 => KEY_F1 + (vk - 0x70) as u16,
        0x7A => KEY_F11,
        0x7B => KEY_F12,
        0x7C..=0x87 => KEY_F13 + (vk - 0x7C) as u16,
        0x08 => KEY_BACKSPACE,
        0x09 => KEY_TAB,
        0x0D => KEY_ENTER,
        0x10 | 0xA0 => KEY_LEFTSHIFT,
        0xA1 => KEY_RIGHTSHIFT,
        0x11 | 0xA2 => KEY_LEFTCTRL,
        0xA3 => KEY_RIGHTCTRL,
        0x12 | 0xA4 => KEY_LEFTALT,
        0xA5 => KEY_RIGHTALT,
        0x13 => KEY_PAUSE,
        0x14 => KEY_CAPSLOCK,
        0x1B => KEY_ESC,
        0x20 => KEY_SPACE,
        0x21 => KEY_PAGEUP,
        0x22 => KEY_PAGEDOWN,
        0x23 => KEY_END,
        0x24 => KEY_HOME,
        0x25 => KEY_LEFT,
        0x26 => KEY_UP,
        0x27 => KEY_RIGHT,
        0x28 => KEY_DOWN,
        0x2C => KEY_SYSRQ,
        0x2D => KEY_INSERT,
        0x2E => KEY_DELETE,
        0x5B => KEY_LEFTMETA,
        0x5C => KEY_RIGHTMETA,
        0x5D => KEY_COMPOSE,
        0x90 => KEY_NUMLOCK,
        0x91 => KEY_SCROLLLOCK,
        0xBA => KEY_SEMICOLON,
        0xBB => KEY_EQUAL,
        0xBC => KEY_COMMA,
        0xBD => KEY_MINUS,
        0xBE => KEY_DOT,
        0xBF => KEY_SLASH,
        0xC0 => KEY_GRAVE,
        0xDB => KEY_LEFTBRACE,
        0xDC => KEY_BACKSLASH,
        0xDD => KEY_RIGHTBRACE,
        0xDE => KEY_APOSTROPHE,
        _ => return None,
    })
}

/// Every Linux key the host's virtual keyboard has.
pub fn all_linux() -> Vec<u16> {
    let mut v: Vec<u16> = (0..=0xFE).filter_map(|vk| vk_to_linux(vk as i16)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// A typed character as the keys that make it on a US keyboard: (key, with Shift). None for one it can't type.
pub fn char_keys(c: char) -> Option<(u16, bool)> {
    use linux::*;
    let up = c.is_ascii_uppercase();
    let l = c.to_ascii_lowercase();
    if l.is_ascii_lowercase() {
        return Some((LETTERS[(l as u8 - b'a') as usize], up));
    }
    Some(match c {
        '1'..='9' => (KEY_1 + (c as u16 - '1' as u16), false),
        '0' => (KEY_0, false),
        '!' => (KEY_1, true),
        '@' => (KEY_1 + 1, true),
        '#' => (KEY_1 + 2, true),
        '$' => (KEY_1 + 3, true),
        '%' => (KEY_1 + 4, true),
        '^' => (KEY_1 + 5, true),
        '&' => (KEY_1 + 6, true),
        '*' => (KEY_1 + 7, true),
        '(' => (KEY_1 + 8, true),
        ')' => (KEY_0, true),
        ' ' => (KEY_SPACE, false),
        '\n' => (KEY_ENTER, false),
        '\t' => (KEY_TAB, false),
        '-' => (KEY_MINUS, false),
        '_' => (KEY_MINUS, true),
        '=' => (KEY_EQUAL, false),
        '+' => (KEY_EQUAL, true),
        '[' => (KEY_LEFTBRACE, false),
        '{' => (KEY_LEFTBRACE, true),
        ']' => (KEY_RIGHTBRACE, false),
        '}' => (KEY_RIGHTBRACE, true),
        '\\' => (KEY_BACKSLASH, false),
        '|' => (KEY_BACKSLASH, true),
        ';' => (KEY_SEMICOLON, false),
        ':' => (KEY_SEMICOLON, true),
        '\'' => (KEY_APOSTROPHE, false),
        '"' => (KEY_APOSTROPHE, true),
        ',' => (KEY_COMMA, false),
        '<' => (KEY_COMMA, true),
        '.' => (KEY_DOT, false),
        '>' => (KEY_DOT, true),
        '/' => (KEY_SLASH, false),
        '?' => (KEY_SLASH, true),
        '`' => (KEY_GRAVE, false),
        '~' => (KEY_GRAVE, true),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_land_on_the_right_linux_key() {
        assert_eq!(vk_to_linux(0x41), Some(30)); // A
        assert_eq!(vk_to_linux(0x5A), Some(44)); // Z
        assert_eq!(vk_to_linux(0x31), Some(2)); // 1
        assert_eq!(vk_to_linux(0x30), Some(11)); // 0
        assert_eq!(vk_to_linux(0x0D), Some(28)); // Enter
        assert_eq!(vk_to_linux(0x26), Some(103)); // Up
        assert_eq!(vk_to_linux(0x74), Some(63)); // F5
        assert_eq!(vk_to_linux(0x7B), Some(88)); // F12
        assert_eq!(vk_to_linux(0x5B), Some(125)); // Super
        assert_eq!(vk_to_linux(0x07), None);
    }

    #[test]
    fn typed_text_has_keys() {
        assert_eq!(char_keys('h'), Some((35, false)));
        assert_eq!(char_keys('H'), Some((35, true)));
        assert_eq!(char_keys('?'), Some((53, true)));
        assert_eq!(char_keys('é'), None);
        assert!(all_linux().len() > 90);
    }
}
