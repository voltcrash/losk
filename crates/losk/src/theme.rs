//! Colours and metrics, matching the dark macOS Accessibility Keyboard.

use gpui::{Hsla, Pixels, Rgba, px, rgb, rgba};

/// Width of one key unit.
pub const UNIT: Pixels = px(46.);
/// Space between neighbouring keys.
pub const GAP: Pixels = px(6.);
/// Padding around the key area.
pub const PADDING: Pixels = px(10.);
/// Padding above the title bar.
pub const TOP_PADDING: Pixels = px(2.);
/// Width of the panel border (`border_1`).
pub const BORDER: Pixels = px(1.);
/// Height of the title bar above the suggestions.
pub const TITLE_BAR_HEIGHT: Pixels = px(30.);
/// Height of the suggestion row, in key units.
pub const SUGGESTION_ROW_UNITS: f32 = 0.85;
pub const KEY_RADIUS: Pixels = px(7.);
/// Width of the light outline around every key.
pub const KEY_BORDER: Pixels = px(1.5);
pub const PANEL_RADIUS: Pixels = px(12.);

pub fn panel() -> Rgba {
    rgb(0x0b0b0c)
}

pub fn panel_border() -> Rgba {
    rgba(0xffffff38)
}

pub fn key() -> Rgba {
    rgb(0x2a2a2c)
}

/// The light outline that sets each key off the black panel.
pub fn key_border() -> Rgba {
    rgb(0x5f5f63)
}

pub fn key_hover() -> Rgba {
    rgb(0x3b3b3e)
}

/// A key that is held down.
pub fn key_pressed() -> Rgba {
    rgb(0x7c7c81)
}

/// A latched modifier: applies to the next key, then turns off.
pub fn key_latched() -> Rgba {
    rgb(0x55555a)
}

pub fn key_latched_border() -> Rgba {
    rgb(0xf2f2f7)
}

/// A locked modifier.
pub fn key_locked() -> Rgba {
    rgb(0x0a84ff)
}

pub fn key_locked_border() -> Rgba {
    rgb(0x64b2ff)
}

pub fn text() -> Hsla {
    gpui::white()
}

pub fn caps_light() -> Rgba {
    rgb(0x30d158)
}

/// The background of a title bar button under the pointer.
pub fn title_button_hover() -> Rgba {
    rgba(0xffffff26)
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
