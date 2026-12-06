//! Individual keys on the on-screen keyboard.

use crate::KeyCode;

/// A modifier key. Mirrors the macOS names; on Linux control maps to Ctrl,
/// option to Alt and command to Super.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Shift,
    Control,
    Option,
    Command,
    /// The `fn` key. It never reaches the system; it switches the function
    /// row and the navigation keys to their alternate meaning.
    Fn,
}

impl Modifier {
    pub const ALL: [Modifier; 5] = [
        Modifier::Shift,
        Modifier::Control,
        Modifier::Option,
        Modifier::Command,
        Modifier::Fn,
    ];

    /// The macOS symbol for the modifier.
    pub fn symbol(self) -> &'static str {
        match self {
            Modifier::Shift => "⇧",
            Modifier::Control => "⌃",
            Modifier::Option => "⌥",
            Modifier::Command => "⌘",
            Modifier::Fn => "fn",
        }
    }

    /// The macOS name for the modifier, as printed on the key.
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Shift => "shift",
            Modifier::Control => "control",
            Modifier::Option => "option",
            Modifier::Command => "command",
            Modifier::Fn => "fn",
        }
    }
}

/// Which physical side a modifier key sits on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

/// A system control printed on the function row (the default meaning of
/// F1–F12 on a Mac keyboard).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SystemControl {
    BrightnessDown,
    BrightnessUp,
    MissionControl,
    Launchpad,
    IlluminationDown,
    IlluminationUp,
    Previous,
    PlayPause,
    Next,
    Mute,
    VolumeDown,
    VolumeUp,
}

impl SystemControl {
    /// The key code sent for the control.
    pub fn code(self) -> KeyCode {
        match self {
            SystemControl::BrightnessDown => KeyCode::BRIGHTNESSDOWN,
            SystemControl::BrightnessUp => KeyCode::BRIGHTNESSUP,
            SystemControl::MissionControl => KeyCode::SCALE,
            SystemControl::Launchpad => KeyCode::DASHBOARD,
            SystemControl::IlluminationDown => KeyCode::KBDILLUMDOWN,
            SystemControl::IlluminationUp => KeyCode::KBDILLUMUP,
            SystemControl::Previous => KeyCode::PREVIOUSSONG,
            SystemControl::PlayPause => KeyCode::PLAYPAUSE,
            SystemControl::Next => KeyCode::NEXTSONG,
            SystemControl::Mute => KeyCode::MUTE,
            SystemControl::VolumeDown => KeyCode::VOLUMEDOWN,
            SystemControl::VolumeUp => KeyCode::VOLUMEUP,
        }
    }

    /// A short glyph for the key face.
    pub fn glyph(self) -> &'static str {
        match self {
            SystemControl::BrightnessDown => "🔅",
            SystemControl::BrightnessUp => "🔆",
            SystemControl::MissionControl => "▦",
            SystemControl::Launchpad => "⊞",
            SystemControl::IlluminationDown => "⌨−",
            SystemControl::IlluminationUp => "⌨+",
            SystemControl::Previous => "⏪",
            SystemControl::PlayPause => "⏯",
            SystemControl::Next => "⏩",
            SystemControl::Mute => "🔇",
            SystemControl::VolumeDown => "🔉",
            SystemControl::VolumeUp => "🔊",
        }
    }
}

/// What pressing a key does.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum KeyAction {
    /// A key that produces a character. `base` and `shifted` are the labels
    /// for a US layout.
    Char {
        code: KeyCode,
        base: &'static str,
        shifted: &'static str,
    },
    /// A named non-character key (return, tab, arrows…).
    Named { code: KeyCode, label: &'static str },
    /// A sticky modifier.
    Modifier(Modifier, Side),
    /// Caps lock toggles and is reported to the system.
    CapsLock,
    /// Function-row key: a system control by default, `F<n>` with fn held.
    Function { n: u8, control: SystemControl },
    /// The power key in the top-right corner. Handled by the app, never sent
    /// raw: a raw `KEY_POWER` would shut down a uinput-backed machine.
    Power,
}

/// One key on the keyboard.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Key {
    /// Stable identifier, unique within a layout.
    pub id: &'static str,
    pub action: KeyAction,
    /// Width in key units (a letter key is 1.0).
    pub width: f32,
}

impl Key {
    pub const fn new(id: &'static str, action: KeyAction, width: f32) -> Self {
        Self { id, action, width }
    }

    pub fn modifier(&self) -> Option<Modifier> {
        match self.action {
            KeyAction::Modifier(m, _) => Some(m),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_controls_use_media_codes() {
        assert_eq!(SystemControl::VolumeUp.code(), KeyCode(115));
        assert_eq!(SystemControl::PlayPause.code(), KeyCode(164));
    }

    #[test]
    fn modifier_reports_kind() {
        let key = Key::new(
            "lshift",
            KeyAction::Modifier(Modifier::Shift, Side::Left),
            2.25,
        );
        assert_eq!(key.modifier(), Some(Modifier::Shift));
        let key = Key::new(
            "a",
            KeyAction::Char {
                code: KeyCode::A,
                base: "a",
                shifted: "A",
            },
            1.0,
        );
        assert_eq!(key.modifier(), None);
    }
}
