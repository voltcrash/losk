//! The keyboard panel view.

use gpui::{
    AnyElement, Context, IntoElement, MouseButton, ParentElement, Pixels, Render, Size, Styled,
    Window, div, prelude::*, px, size,
};
use losk_core::layout::ROW_UNITS;
use losk_core::{Cell, Key, KeyAction, KeyboardState, Layout, ModState, Output};

use crate::theme;

pub struct KeyboardView {
    layout: Layout,
    state: KeyboardState,
}

/// How a key's label sits on its face.
#[derive(Copy, Clone)]
enum Align {
    Center,
    BottomLeft,
    BottomRight,
}

impl KeyboardView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            layout: Layout::mac_us(),
            state: KeyboardState::new(),
        }
    }

    /// The window size needed for the US layout.
    pub fn window_size() -> Size<Pixels> {
        let layout = Layout::mac_us();
        let rows: f32 = layout.rows.iter().map(|r| r.height).sum();
        size(
            theme::UNIT * ROW_UNITS + theme::PADDING * 2.,
            theme::UNIT * rows + theme::TOOLBAR_HEIGHT + theme::PADDING * 2.,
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

    fn emit(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Key(event) => log::info!(
                    "key {} {}",
                    event.code.0,
                    if event.pressed { "down" } else { "up" }
                ),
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

    fn render_key(&self, key: &Key, align: Align, cx: &mut Context<Self>) -> AnyElement {
        let id = key.id;
        let face = self.state.face(key);
        let bg = self.key_color(key);
        let is_char = matches!(key.action, KeyAction::Char { .. });
        let is_function = matches!(key.action, KeyAction::Function { .. });
        let big = is_char && face.secondary.is_none() || matches!(key.action, KeyAction::Power);

        let mut label = div().flex().flex_col().text_color(theme::text());
        let primary = div()
            .text_size(if big { px(17.) } else { px(12.) })
            .child(face.primary.clone());
        match (&face.secondary, is_function) {
            (Some(secondary), true) => {
                label = label.items_center().child(primary).child(
                    div()
                        .text_size(px(9.))
                        .text_color(theme::text_secondary())
                        .child(secondary.clone()),
                );
            }
            (Some(secondary), false) => {
                let secondary = div()
                    .text_size(if is_char { px(13.) } else { px(11.) })
                    .text_color(theme::text_secondary())
                    .child(secondary.clone());
                label = label.child(secondary).child(primary);
                label = match align {
                    Align::BottomRight => label.items_end(),
                    Align::BottomLeft => label.items_start(),
                    Align::Center => label.items_center(),
                };
            }
            (None, _) => label = label.child(primary),
        }

        let mut face_el = div()
            .id(id)
            .relative()
            .size_full()
            .rounded(theme::KEY_RADIUS)
            .bg(bg)
            .hover(|s| s.bg(theme::key_hover()))
            .flex()
            .px(px(6.))
            .py(px(3.))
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
        // A held or latched key keeps its colour under the pointer.
        if bg != theme::key() {
            face_el = face_el.hover(move |s| s.bg(bg));
        }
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
                            .child(self.render_key(top, Align::Center, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.render_key(bottom, Align::Center, cx)),
                    ),
            ),
        }
        .into_any_element()
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .on_click(cx.listener(|_, _, _, cx| cx.quit())),
            )
    }
}

impl Render for KeyboardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = self
            .layout
            .rows
            .clone()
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
            .pt(px(4.))
            .bg(theme::panel())
            .border_1()
            .border_color(theme::panel_border())
            .rounded(theme::PANEL_RADIUS)
            .child(self.render_toolbar(cx))
            .children(rows)
    }
}
