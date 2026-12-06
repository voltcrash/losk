//! losk: a Linux on-screen keyboard modelled on the macOS Accessibility
//! Keyboard.

mod app;
mod assets;
mod hot_corner;
mod keyboard;
mod theme;

use gpui::App;
use losk_inject::{Injector, LogInjector, VirtualKeyboard};

use crate::app::Losk;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("losk=info,warn"))
        .init();

    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            Losk::init(injector(), true, cx);
            hot_corner::open(cx);
        });
}

/// The Wayland virtual keyboard, or a logging stand-in if the compositor
/// does not offer one.
fn injector() -> Box<dyn Injector> {
    match VirtualKeyboard::connect() {
        Ok(keyboard) => Box::new(keyboard),
        Err(err) => {
            log::warn!("keys will only be logged: {err:#}");
            Box::new(LogInjector)
        }
    }
}
