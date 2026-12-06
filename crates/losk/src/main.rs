//! losk: a Linux on-screen keyboard modelled on the macOS Accessibility
//! Keyboard.

mod assets;
mod keyboard;
mod theme;

use losk_inject::{Injector, LogInjector, VirtualKeyboard};

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, AppContext, Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
    point, px,
};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("losk=info,warn"))
        .init();

    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            let size = keyboard::KeyboardView::window_size();
            let options = WindowOptions {
                titlebar: None,
                focus: false,
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size,
                })),
                app_id: Some("losk".into()),
                window_background: WindowBackgroundAppearance::Transparent,
                kind: WindowKind::LayerShell(LayerShellOptions {
                    namespace: "losk".into(),
                    layer: Layer::Overlay,
                    anchor: Anchor::BOTTOM,
                    margin: Some((px(0.), px(0.), px(24.), px(0.))),
                    // Never take keyboard focus: keys must reach the app the
                    // user is typing into.
                    keyboard_interactivity: KeyboardInteractivity::None,
                    ..Default::default()
                }),
                ..Default::default()
            };
            let injector = injector();
            let window = cx.open_window(options, |_, cx| {
                cx.new(|_| keyboard::KeyboardView::new(injector))
            });
            cx.spawn(async move |cx| {
                if let Err(err) = window.await {
                    log::error!("could not open the keyboard window: {err:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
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
