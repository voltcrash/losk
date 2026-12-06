//! Platform-independent model of the losk on-screen keyboard.
//!
//! Everything in this crate is pure logic with no I/O, so it can be unit
//! tested without a compositor. The UI and injection crates build on it.

pub mod keycode;

pub use keycode::KeyCode;
pub mod key;
pub use key::{Key, KeyAction, Modifier, Side, SystemControl};
pub mod layout;
pub use layout::{Cell, Layout, Row};
pub mod state;
pub use state::{KeyEvent, KeyFace, KeyboardState, ModState, Output};
pub mod dwell;
pub use dwell::{Dwell, DwellConfig};
pub mod fade;
pub use fade::{Fade, FadeConfig};
pub mod suggest;
pub use suggest::{Suggester, TextEffect};
pub mod power;
pub use power::{PowerAction, PowerMenu};
