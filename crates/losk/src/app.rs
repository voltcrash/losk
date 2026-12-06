//! App-wide state: the keyboard view and whether its panel is on screen.

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, AppContext, Bounds, Entity, Global, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, px,
};
use losk_inject::Injector;

use crate::keyboard::KeyboardView;

enum Panel {
    Hidden,
    /// The window has been requested but does not exist yet.
    Opening,
    Shown(WindowHandle<KeyboardView>),
}

/// The keyboard outlives its window: hiding and showing the panel keeps
/// modifier state and the virtual keyboard connection.
pub struct Losk {
    keyboard: Entity<KeyboardView>,
    panel: Panel,
}

impl Global for Losk {}

impl Losk {
    pub fn init(injector: Box<dyn Injector>, show: bool, cx: &mut App) {
        let keyboard = cx.new(|_| KeyboardView::new(injector));
        cx.set_global(Losk {
            keyboard,
            panel: Panel::Hidden,
        });
        if show {
            Self::show(cx);
        }
    }

    pub fn toggle(cx: &mut App) {
        match cx.global::<Losk>().panel {
            Panel::Hidden => Self::show(cx),
            Panel::Shown(_) => Self::hide(cx),
            // Ignore toggles until the window exists.
            Panel::Opening => {}
        }
    }

    pub fn show(cx: &mut App) {
        let this = cx.global_mut::<Losk>();
        if !matches!(this.panel, Panel::Hidden) {
            return;
        }
        this.panel = Panel::Opening;
        let keyboard = this.keyboard.clone();
        let window = cx.open_window(panel_options(), move |_, _| keyboard);
        cx.spawn(async move |cx| {
            let result = window.await;
            cx.update(|cx| {
                let this = cx.global_mut::<Losk>();
                match result {
                    Ok(handle) => {
                        log::info!("keyboard shown");
                        this.panel = Panel::Shown(handle);
                    }
                    Err(err) => {
                        log::error!("could not open the keyboard window: {err:#}");
                        this.panel = Panel::Hidden;
                    }
                }
            });
        })
        .detach();
    }

    pub fn hide(cx: &mut App) {
        let this = cx.global_mut::<Losk>();
        let Panel::Shown(handle) = std::mem::replace(&mut this.panel, Panel::Hidden) else {
            return;
        };
        let keyboard = this.keyboard.clone();
        // Never leave a key stuck down in the focused app.
        keyboard.update(cx, |keyboard, cx| keyboard.release_all(cx));
        handle
            .update(cx, |_, window, _| window.remove_window())
            .ok();
        log::info!("keyboard hidden");
    }
}

fn panel_options() -> WindowOptions {
    WindowOptions {
        titlebar: None,
        focus: false,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: KeyboardView::window_size(),
        })),
        app_id: Some("losk".into()),
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: "losk".into(),
            layer: Layer::Overlay,
            anchor: Anchor::BOTTOM,
            margin: Some((px(0.), px(0.), px(24.), px(0.))),
            // Never take keyboard focus: keys must reach the app the user is
            // typing into.
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        }),
        ..Default::default()
    }
}
