//! The hot corner: a tiny invisible layer-shell surface in the top-right
//! corner of the screen. Pushing the pointer into it shows or hides the
//! keyboard, like a macOS hot corner.

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, AppContext, Bounds, Context, IntoElement, Pixels, Render, Window,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div, point, prelude::*,
    px, size,
};

use crate::app::Losk;

/// Side length of the corner surface. The pointer stops at the screen edge,
/// so a couple of pixels are enough to catch it without covering anything.
const SIZE: Pixels = px(2.);

#[derive(Default)]
struct HotCorner {
    /// Whether the pointer is in the corner. The keyboard toggles once per
    /// visit: the pointer has to leave and come back to toggle again.
    inside: bool,
}

impl Render for HotCorner {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("hot-corner")
            .size_full()
            // Only real pointer motion counts as entering. gpui starts every
            // window with the pointer at (0, 0), which is inside this tiny
            // surface, so its first hover report is not a visit.
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                if !this.inside {
                    this.inside = true;
                    Losk::toggle(cx);
                }
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                if !*hovered {
                    this.inside = false;
                }
            }))
    }
}

/// Opens the hot-corner surface.
pub fn open(cx: &mut App) {
    let options = WindowOptions {
        titlebar: None,
        focus: false,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: size(SIZE, SIZE),
        })),
        app_id: Some("losk".into()),
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: "losk-hot-corner".into(),
            layer: Layer::Overlay,
            anchor: Anchor::TOP | Anchor::RIGHT,
            // Stay in the real corner even when a bar reserves that edge;
            // with the default zone of 0 the compositor moves the surface
            // out of the bar's way.
            exclusive_zone: Some(px(-1.)),
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        }),
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| cx.new(|_| HotCorner::default()));
    cx.spawn(async move |_| {
        if let Err(err) = window.await {
            log::error!("could not open the hot corner: {err:#}");
        }
    })
    .detach();
}
