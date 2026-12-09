//! losk: a Linux on-screen keyboard modelled on the macOS Accessibility
//! Keyboard.

mod app;
mod assets;
mod control;
mod hot_corner;
mod keyboard;
mod settings;
mod theme;

use std::os::unix::net::{UnixListener, UnixStream};

use gpui::App;
use losk_inject::{Injector, LogInjector, VirtualKeyboard};

use crate::app::Losk;
use crate::control::{Claim, Command};

const USAGE: &str = "\
Usage: losk [--hidden | --show | --hide | --toggle]

Shows the on-screen keyboard. Push the pointer into the top-right corner of
the screen to hide or show it.

Only one losk runs per session. If it is already running, losk shows its
keyboard (or does what the option says) and exits.

Options:
  --hidden    Start with the keyboard hidden (useful for autostart)
  --show      Show the keyboard
  --hide      Hide the keyboard
  --toggle    Show the keyboard if it is hidden, hide it otherwise
              (useful for a compositor keybinding)
  -h, --help  Print this help
";

/// What the command line asks for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Request {
    /// Start in the background, or leave a running losk alone.
    Hidden,
    Command(Command),
}

fn main() {
    let mut request = Request::Command(Command::Show);
    for arg in std::env::args().skip(1) {
        request = match arg.as_str() {
            "--hidden" => Request::Hidden,
            "--show" => Request::Command(Command::Show),
            "--hide" => Request::Command(Command::Hide),
            "--toggle" => Request::Command(Command::Toggle),
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            other => {
                eprintln!("losk: unknown argument {other:?}\n\n{USAGE}");
                std::process::exit(2);
            }
        };
    }

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("losk=info,warn"))
        .init();

    // `--hide` never starts losk, so it only looks for a running one
    // rather than claiming the socket.
    if request == Request::Command(Command::Hide) {
        if let Some(stream) = control::socket_path().and_then(|path| UnixStream::connect(path).ok())
            && let Err(err) = control::send(stream, Command::Hide)
        {
            eprintln!("losk: could not reach the running losk: {err}");
            std::process::exit(1);
        }
        return;
    }

    let listener = match control::socket_path().map(|path| control::claim(&path)) {
        Some(Ok(Claim::Owner(listener))) => Some(listener),
        Some(Ok(Claim::Running(stream))) => {
            if let Request::Command(command) = request
                && let Err(err) = control::send(stream, command)
            {
                eprintln!("losk: could not reach the running losk: {err}");
                std::process::exit(1);
            }
            return;
        }
        Some(Err(err)) => {
            log::warn!("cannot check for a running losk: {err}");
            None
        }
        None => {
            log::warn!("XDG_RUNTIME_DIR is not set; cannot check for a running losk");
            None
        }
    };
    let show = request != Request::Hidden;

    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            Losk::init(injector(), show, cx);
            hot_corner::init(cx);
            if let Some(listener) = listener {
                listen(listener, cx);
            }
        });
}

/// Carries out commands from later `losk` invocations.
fn listen(listener: UnixListener, cx: &mut App) {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        control::serve(listener, |command| {
            tx.send_blocking(command).ok();
        })
    });
    cx.spawn(async move |cx| {
        while let Ok(command) = rx.recv().await {
            cx.update(|cx| Losk::command(command, cx));
        }
    })
    .detach();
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
