//! Linux evdev key codes (see `linux/input-event-codes.h`).
//!
//! Both the Wayland virtual-keyboard protocol and `/dev/uinput` speak evdev
//! codes, so the core model uses them directly.

/// An evdev key code such as `KEY_A` (30).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyCode(pub u16);

impl KeyCode {
    pub const ESC: Self = Self(1);
    pub const NUM_1: Self = Self(2);
    pub const NUM_2: Self = Self(3);
    pub const NUM_3: Self = Self(4);
    pub const NUM_4: Self = Self(5);
    pub const NUM_5: Self = Self(6);
    pub const NUM_6: Self = Self(7);
    pub const NUM_7: Self = Self(8);
    pub const NUM_8: Self = Self(9);
    pub const NUM_9: Self = Self(10);
    pub const NUM_0: Self = Self(11);
    pub const MINUS: Self = Self(12);
    pub const EQUAL: Self = Self(13);
    pub const BACKSPACE: Self = Self(14);
    pub const TAB: Self = Self(15);
    pub const Q: Self = Self(16);
    pub const W: Self = Self(17);
    pub const E: Self = Self(18);
    pub const R: Self = Self(19);
    pub const T: Self = Self(20);
    pub const Y: Self = Self(21);
    pub const U: Self = Self(22);
    pub const I: Self = Self(23);
    pub const O: Self = Self(24);
    pub const P: Self = Self(25);
    pub const LEFTBRACE: Self = Self(26);
    pub const RIGHTBRACE: Self = Self(27);
    pub const ENTER: Self = Self(28);
    pub const LEFTCTRL: Self = Self(29);
    pub const A: Self = Self(30);
    pub const S: Self = Self(31);
    pub const D: Self = Self(32);
    pub const F: Self = Self(33);
    pub const G: Self = Self(34);
    pub const H: Self = Self(35);
    pub const J: Self = Self(36);
    pub const K: Self = Self(37);
    pub const L: Self = Self(38);
    pub const SEMICOLON: Self = Self(39);
    pub const APOSTROPHE: Self = Self(40);
    pub const GRAVE: Self = Self(41);
    pub const LEFTSHIFT: Self = Self(42);
    pub const BACKSLASH: Self = Self(43);
    pub const Z: Self = Self(44);
    pub const X: Self = Self(45);
    pub const C: Self = Self(46);
    pub const V: Self = Self(47);
    pub const B: Self = Self(48);
    pub const N: Self = Self(49);
    pub const M: Self = Self(50);
    pub const COMMA: Self = Self(51);
    pub const DOT: Self = Self(52);
    pub const SLASH: Self = Self(53);
    pub const RIGHTSHIFT: Self = Self(54);
    pub const LEFTALT: Self = Self(56);
    pub const SPACE: Self = Self(57);
    pub const CAPSLOCK: Self = Self(58);
    pub const F1: Self = Self(59);
    pub const F2: Self = Self(60);
    pub const F3: Self = Self(61);
    pub const F4: Self = Self(62);
    pub const F5: Self = Self(63);
    pub const F6: Self = Self(64);
    pub const F7: Self = Self(65);
    pub const F8: Self = Self(66);
    pub const F9: Self = Self(67);
    pub const F10: Self = Self(68);
    pub const F11: Self = Self(87);
    pub const F12: Self = Self(88);
    pub const RIGHTCTRL: Self = Self(97);
    pub const RIGHTALT: Self = Self(100);
    pub const HOME: Self = Self(102);
    pub const UP: Self = Self(103);
    pub const PAGEUP: Self = Self(104);
    pub const LEFT: Self = Self(105);
    pub const RIGHT: Self = Self(106);
    pub const END: Self = Self(107);
    pub const DOWN: Self = Self(108);
    pub const PAGEDOWN: Self = Self(109);
    pub const DELETE: Self = Self(111);
    pub const MUTE: Self = Self(113);
    pub const VOLUMEDOWN: Self = Self(114);
    pub const VOLUMEUP: Self = Self(115);
    pub const SCALE: Self = Self(120);
    pub const LEFTMETA: Self = Self(125);
    pub const RIGHTMETA: Self = Self(126);
    pub const NEXTSONG: Self = Self(163);
    pub const PLAYPAUSE: Self = Self(164);
    pub const PREVIOUSSONG: Self = Self(165);
    pub const DASHBOARD: Self = Self(204);
    pub const BRIGHTNESSDOWN: Self = Self(224);
    pub const BRIGHTNESSUP: Self = Self(225);
    pub const KBDILLUMDOWN: Self = Self(229);
    pub const KBDILLUMUP: Self = Self(230);

    /// The F-key for a 1-based index (`1..=12`).
    pub fn function(n: u8) -> Option<Self> {
        const KEYS: [KeyCode; 12] = [
            KeyCode::F1,
            KeyCode::F2,
            KeyCode::F3,
            KeyCode::F4,
            KeyCode::F5,
            KeyCode::F6,
            KeyCode::F7,
            KeyCode::F8,
            KeyCode::F9,
            KeyCode::F10,
            KeyCode::F11,
            KeyCode::F12,
        ];
        KEYS.get(usize::from(n).checked_sub(1)?).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_keys_map_to_evdev_codes() {
        assert_eq!(KeyCode::function(1), Some(KeyCode::F1));
        assert_eq!(KeyCode::function(10), Some(KeyCode(68)));
        assert_eq!(KeyCode::function(11), Some(KeyCode(87)));
        assert_eq!(KeyCode::function(12), Some(KeyCode(88)));
        assert_eq!(KeyCode::function(0), None);
        assert_eq!(KeyCode::function(13), None);
    }
}
