//! The keyboard panel view.

use gpui::{
    AnyElement, Context, Div, IntoElement, MouseButton, ParentElement, Pixels, Render, Size,
    Styled, Window, div, prelude::*, px, size, svg,
};
use losk_core::layout::ROW_UNITS;
use losk_core::{Cell, Key, KeyAction, KeyFace, KeyboardState, Layout, ModState, Output};

use losk_inject::Injector;

use crate::app::Losk;
use crate::{assets, theme};

pub struct KeyboardView {
    layout: Layout,
    state: KeyboardState,
    injector: Box<dyn Injector>,
}

/// How a key's label sits on its face.
#[derive(Copy, Clone)]
enum Align {
    Center,
    BottomLeft,
    BottomRight,
}

impl KeyboardView {
    pub fn new(injector: Box<dyn Injector>) -> Self {
        Self {
            layout: Layout::mac_us(),
            state: KeyboardState::new(),
            injector,
        }
    }

    /// The window size needed for the US layout.
    pub fn window_size() -> Size<Pixels> {
        let layout = Layout::mac_us();
        let rows: f32 = layout.rows.iter().map(|r| r.height).sum();
        size(
            theme::UNIT * ROW_UNITS + theme::PADDING * 2. + theme::BORDER * 2.,
            theme::UNIT * rows
                + theme::TOOLBAR_HEIGHT
                + theme::TOP_PADDING
                + theme::PADDING
                + theme::BORDER * 2.,
        )
    }

    fn find(&self, id: &str) -> Option<Key> {
        self.layout.key(id).copied()
    }

    fn press(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if let Some(key) = self.find(id) {
            let out = self.state.press(&key);
            self.emit(out);
            cx.notify();
        }
    }

    fn release(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if let Some(key) = self.find(id) {
            let out = self.state.release(&key);
            if !out.is_empty() {
                self.emit(out);
                cx.notify();
            }
        }
    }

    /// Lets go of every held key.
    pub fn release_all(&mut self, cx: &mut Context<Self>) {
        let out = self.state.release_all();
        if !out.is_empty() {
            self.emit(out);
            cx.notify();
        }
    }

    fn emit(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Key(event) => {
                    if let Err(err) = self.injector.send(event) {
                        log::error!("could not send key {}: {err:#}", event.code.0);
                    }
                }
                Output::Power => log::info!("power key pressed"),
            }
        }
    }

    fn key_color(&self, key: &Key) -> gpui::Rgba {
        if let KeyAction::Modifier(m, side) = key.action
            && self.state.modifier_key_active(m, side)
        {
            return match self.state.modifier(m) {
                ModState::Locked => theme::key_locked(),
                _ => theme::key_pressed(),
            };
        }
        if self.state.is_held(key) {
            theme::key_pressed()
        } else {
            theme::key()
        }
    }

    /// The text and icons on a key face.
    fn render_label(&self, key: &Key, face: &KeyFace, align: Align) -> Div {
        let small = |text: &str, size: Pixels| {
            div()
                .text_size(size)
                .text_color(theme::text_secondary())
                .child(text.to_owned())
        };
        let label = div().flex().flex_col().text_color(theme::text());

        let icon = match key.action {
            // The icon shows the default meaning; with fn the key reads F<n>.
            KeyAction::Function { control, .. } if face.secondary.is_some() => {
                Some(assets::control_icon(control))
            }
            KeyAction::Power => Some(assets::POWER_ICON),
            _ => None,
        };
        if let Some(icon) = icon {
            let label = label
                .items_center()
                .gap(px(1.))
                .child(svg().path(icon).size(px(15.)).text_color(theme::text()));
            return match &face.secondary {
                Some(secondary) => label.child(small(secondary, px(9.))),
                None => label,
            };
        }

        let is_char = matches!(key.action, KeyAction::Char { .. });
        let big = is_char && face.secondary.is_none();
        let primary = div()
            .text_size(if big {
                px(17.)
            } else if is_char {
                // The unshifted symbol under its shifted one.
                px(14.)
            } else {
                fit_text(&face.primary, key.width)
            })
            .child(face.primary.clone());
        let Some(secondary) = &face.secondary else {
            return label.child(primary);
        };
        // Shifted symbols and modifier glyphs sit above the main label.
        let label = label.child(small(secondary, px(11.))).child(primary);
        match align {
            Align::BottomRight => label.items_end(),
            Align::BottomLeft => label.items_start(),
            Align::Center => label.items_center(),
        }
    }

    fn render_key(&self, key: &Key, align: Align, cx: &mut Context<Self>) -> AnyElement {
        let id = key.id;
        let face = self.state.face(key);
        let bg = self.key_color(key);
        let label = self.render_label(key, &face, align);
        let mut face_el = div()
            .id(id)
            .relative()
            .size_full()
            .rounded(theme::KEY_RADIUS)
            .bg(bg)
            // A held or latched key keeps its colour under the pointer.
            .hover(move |s| {
                s.bg(if bg == theme::key() {
                    theme::key_hover()
                } else {
                    bg
                })
            })
            .overflow_hidden()
            .flex()
            .px(px(5.))
            .py(px(2.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.press(id, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.release(id, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.release(id, cx)),
            );
        face_el = match align {
            Align::Center => face_el.items_center().justify_center(),
            Align::BottomLeft => face_el.items_end().justify_start(),
            Align::BottomRight => face_el.items_end().justify_end(),
        };
        if matches!(key.action, KeyAction::CapsLock) {
            let light = if self.state.caps_lock() {
                theme::caps_light()
            } else {
                gpui::rgba(0xffffff30)
            };
            face_el = face_el.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left(px(7.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(light),
            );
        }
        face_el.child(label).into_any_element()
    }

    fn render_cell(&self, cell: &Cell, offset: f32, cx: &mut Context<Self>) -> AnyElement {
        let width = theme::UNIT * cell.width();
        let gap = theme::GAP / 2.;
        let align = |key: &Key| match key.action {
            KeyAction::Char { .. } | KeyAction::Function { .. } | KeyAction::Power => Align::Center,
            KeyAction::Named { label, .. } if label.chars().count() <= 1 => Align::Center,
            KeyAction::Modifier(..) | KeyAction::Named { .. } | KeyAction::CapsLock => {
                if offset + cell.width() / 2. > ROW_UNITS / 2. {
                    Align::BottomRight
                } else {
                    Align::BottomLeft
                }
            }
        };
        let slot = div().w(width).h_full().p(gap);
        match cell {
            Cell::Single(key) => slot.child(self.render_key(key, align(key), cx)),
            Cell::Stacked { top, bottom } => slot.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(self.render_key(top, Align::Center, cx)),
                    )
                    .child(div().flex_1().min_h_0().child(self.render_key(
                        bottom,
                        Align::Center,
                        cx,
                    ))),
            ),
        }
        .into_any_element()
    }

    fn render_toolbar(&self) -> impl IntoElement {
        div()
            .h(theme::TOOLBAR_HEIGHT)
            .flex()
            .flex_row()
            .items_center()
            .px(theme::GAP / 2.)
            .child(
                div()
                    .id("close")
                    .size(px(12.))
                    .rounded_full()
                    .bg(theme::close_button())
                    // Hiding releases held keys; see `Losk::hide`.
                    .on_click(|_, _, cx| Losk::hide(cx)),
            )
    }
}

impl Render for KeyboardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = self
            .layout
            .rows
            .iter()
            .map(|row| {
                let mut offset = 0.;
                let cells: Vec<AnyElement> = row
                    .cells
                    .iter()
                    .map(|cell| {
                        let el = self.render_cell(cell, offset, cx);
                        offset += cell.width();
                        el
                    })
                    .collect();
                div()
                    .flex()
                    .flex_row()
                    .h(theme::UNIT * row.height)
                    .children(cells)
                    .into_any_element()
            })
            .collect();

        div()
            .size_full()
            .flex()
            .flex_col()
            .p(theme::PADDING)
            .pt(theme::TOP_PADDING)
            .bg(theme::panel())
            .border_1()
            .border_color(theme::panel_border())
            .rounded(theme::PANEL_RADIUS)
            .child(self.render_toolbar())
            .children(rows)
    }
}

/// A label size that fits `text` on one line of a key `width` units wide.
fn fit_text(text: &str, width: f32) -> Pixels {
    /// Average advance of a lowercase sans-serif glyph, in ems.
    const EM_PER_CHAR: f32 = 0.63;
    const MAX: f32 = 10.5;
    let available = f32::from(theme::UNIT * width - theme::GAP - px(10.));
    let chars = text.chars().count().max(1) as f32;
    px((available / (chars * EM_PER_CHAR)).min(MAX))
}
