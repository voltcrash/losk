//! losk: a Linux on-screen keyboard modelled on the macOS Accessibility
//! Keyboard.

mod app;
mod assets;
mod hot_corner;
mod keyboard;
mod settings;
mod theme;

use gpui::App;
use losk_inject::{Injector, LogInjector, VirtualKeyboard};

use crate::app::Losk;

const USAGE: &str = "\
Usage: losk [--hidden]

Shows the on-screen keyboard. Push the pointer into the top-right corner of
the screen to hide or show it.

Options:
  --hidden    Start with the keyboard hidden (useful for autostart)
  -h, --help  Print this help
";

fn main() {
    let mut show = true;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--hidden" => show = false,
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            other => {
                eprintln!("losk: unknown argument {other:?}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("losk=info,warn"))
        .init();

    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            Losk::init(injector(), show, cx);
            hot_corner::init(cx);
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
