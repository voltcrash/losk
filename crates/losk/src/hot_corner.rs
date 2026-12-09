//! The hot corner: a tiny invisible layer-shell surface in the top-right
//! corner of every screen. Pushing the pointer into it shows or hides the
//! keyboard, like a macOS hot corner.

use std::collections::HashMap;

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, AppContext, Bounds, Context, DisplayEvent, DisplayId, Global, IntoElement, Pixels, Render,
    Subscription, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, point, prelude::*, px, size,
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

/// The corners on screen, one per display, and the subscription that adds
/// and removes them as displays come and go. A corner whose window is still
/// opening has no handle yet.
struct HotCorners {
    corners: HashMap<Option<DisplayId>, Option<WindowHandle<HotCorner>>>,
    _displays: Subscription,
}

impl Global for HotCorners {}

/// Opens a hot corner on every display, and on each display connected later.
pub fn init(cx: &mut App) {
    let displays = cx.observe_displays(|event, cx| match event {
        DisplayEvent::Added(id) => open(Some(id), cx),
        DisplayEvent::Removed(id) => close(Some(id), cx),
        _ => {}
    });
    cx.set_global(HotCorners {
        corners: HashMap::new(),
        _displays: displays,
    });

    let ids: Vec<DisplayId> = cx.displays().iter().map(|display| display.id()).collect();
    if ids.is_empty() {
        // No outputs known yet: let the compositor pick one.
        open(None, cx);
    }
    for id in ids {
        open(Some(id), cx);
    }
}

/// Opens the hot-corner surface on `display`, or on the compositor's choice
/// of output with `None`.
fn open(display: Option<DisplayId>, cx: &mut App) {
    let corners = &mut cx.global_mut::<HotCorners>().corners;
    if corners.contains_key(&display) {
        return;
    }
    corners.insert(display, None);
    let options = WindowOptions {
        titlebar: None,
        focus: false,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: size(SIZE, SIZE),
        })),
        display_id: display,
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
    cx.spawn(async move |cx| {
        let result = window.await;
        cx.update(|cx| {
            let corners = &mut cx.global_mut::<HotCorners>().corners;
            match result {
                // The display went away while its corner was opening.
                Ok(handle) if !corners.contains_key(&display) => remove(handle, cx),
                Ok(handle) => {
                    log::debug!("hot corner open on display {display:?}");
                    corners.insert(display, Some(handle));
                }
                Err(err) => {
                    log::error!("could not open the hot corner: {err:#}");
                    corners.remove(&display);
                }
            }
        });
    })
    .detach();
}

/// Closes the hot corner of a display that went away.
fn close(display: Option<DisplayId>, cx: &mut App) {
    // A corner still opening is closed once it exists; see `open`.
    if let Some(Some(handle)) = cx.global_mut::<HotCorners>().corners.remove(&display) {
        remove(handle, cx);
    }
}

fn remove(handle: WindowHandle<HotCorner>, cx: &mut App) {
    // The compositor may already have closed the surface with its output.
    handle
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}
