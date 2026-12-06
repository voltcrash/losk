//! Colours and metrics, matching the dark macOS Accessibility Keyboard.

use gpui::{Hsla, Pixels, Rgba, px, rgb, rgba};

/// Width of one key unit.
pub const UNIT: Pixels = px(44.);
/// Space between neighbouring keys.
pub const GAP: Pixels = px(5.);
/// Padding around the key area.
pub const PADDING: Pixels = px(10.);
/// Padding above the toolbar.
pub const TOP_PADDING: Pixels = px(4.);
/// Width of the panel border (`border_1`).
pub const BORDER: Pixels = px(1.);
/// Height of the toolbar above the keys.
pub const TOOLBAR_HEIGHT: Pixels = px(28.);
pub const KEY_RADIUS: Pixels = px(6.);
pub const PANEL_RADIUS: Pixels = px(12.);

pub fn panel() -> Rgba {
    rgba(0x1e1e20f0)
}

pub fn panel_border() -> Rgba {
    rgba(0xffffff1f)
}

pub fn key() -> Rgba {
    rgb(0x4a4a4e)
}

pub fn key_hover() -> Rgba {
    rgb(0x5a5a5f)
}

/// A key that is held down, or a latched modifier.
pub fn key_pressed() -> Rgba {
    rgb(0x8e8e93)
}

/// A locked modifier.
pub fn key_locked() -> Rgba {
    rgb(0x0a84ff)
}

pub fn text() -> Hsla {
    gpui::white()
}

pub fn text_secondary() -> Rgba {
    rgba(0xffffffb0)
}

pub fn caps_light() -> Rgba {
    rgb(0x30d158)
}

pub fn close_button() -> Rgba {
    rgb(0xff5f57)
}

/// The rising fill on a key being dwelt on.
pub fn dwell_fill() -> Rgba {
    rgba(0xffffff40)
}

/// Background of menus drawn over the keys.
pub fn overlay() -> Rgba {
    rgb(0x1e1e20)
}

/// A button that carries out something drastic, like shutting down.
pub fn danger() -> Rgba {
    rgb(0xa8322d)
}

pub fn danger_hover() -> Rgba {
    rgb(0xc03a34)
}
