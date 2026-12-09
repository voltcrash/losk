//! The keyboard panel view.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, Div, IntoElement, MouseButton, MouseMoveEvent, ParentElement, Pixels,
    Point, Render, SharedString, Size, Styled, Task, Window, div, prelude::*, px, relative, size,
    svg,
};
use losk_core::KeyCode;
use losk_core::layout::ROW_UNITS;
use losk_core::{
    Cell, Dwell, Fade, Key, KeyAction, KeyEvent, KeyFace, KeyboardState, Layout, ModState, Output,
    PowerAction, PowerMenu, Suggester, TextEffect,
};

use losk_inject::Injector;

use crate::app::Losk;
use crate::settings::Settings;
use crate::{assets, theme};

pub struct KeyboardView {
    layout: Layout,
    state: KeyboardState,
    injector: Box<dyn Injector>,
    dwell: Dwell<Target>,
    dwell_enabled: bool,
    /// Whether the dwell timer is running. It runs only while a click is
    /// pending, so an idle or hidden panel doesn't wake up.
    dwell_ticking: bool,
    /// The target under the pointer and the last pointer position.
    hovered: Option<Target>,
    pointer: Point<Pixels>,
    fade: Fade,
    /// Wakes the view when the fade opacity next changes.
    fade_task: Option<Task<()>>,
    suggester: Suggester,
    /// The suggestions on screen, so a click picks the word it showed.
    suggestions: Vec<String>,
    /// The power key's menu, drawn over the keys while open.
    power: PowerMenu,
    /// Whether the Options menu covers the keys. At most one menu is open.
    options_open: bool,
    settings: Settings,
    /// Where settings are saved, if there is a config directory.
    settings_path: Option<PathBuf>,
}

/// How many typing suggestions the suggestion row shows.
const SUGGESTIONS: usize = 6;

/// Something on the panel that can be clicked by dwelling on it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Target {
    Key(&'static str),
    Close,
    DwellToggle,
    Suggestion(usize),
    Power(PowerAction),
    PowerCancel,
    OptionsToggle,
    OptionsDone,
    Setting(Setting),
}

/// One choice in the Options menu.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Setting {
    Suggestions(bool),
    /// Fade after this many idle seconds, or never.
    FadeAfter(Option<u64>),
    /// Faded opacity in percent.
    FadeOpacity(u8),
    DwellDelayMs(u64),
}

impl Setting {
    /// The Options menu: a label and the choices for each row.
    const ROWS: [(&'static str, &'static [Setting]); 4] = [
        (
            "Typing suggestions",
            &[Setting::Suggestions(true), Setting::Suggestions(false)],
        ),
        (
            "Fade after inactivity",
            &[
                Setting::FadeAfter(None),
                Setting::FadeAfter(Some(5)),
                Setting::FadeAfter(Some(10)),
                Setting::FadeAfter(Some(30)),
            ],
        ),
        (
            "Faded opacity",
            &[
                Setting::FadeOpacity(20),
                Setting::FadeOpacity(35),
                Setting::FadeOpacity(50),
            ],
        ),
        (
            "Dwell time",
            &[
                Setting::DwellDelayMs(500),
                Setting::DwellDelayMs(1000),
                Setting::DwellDelayMs(1500),
                Setting::DwellDelayMs(2000),
            ],
        ),
    ];

    fn label(self) -> String {
        match self {
            Setting::Suggestions(true) => "On".into(),
            Setting::Suggestions(false) => "Off".into(),
            Setting::FadeAfter(None) => "Never".into(),
            Setting::FadeAfter(Some(secs)) => format!("{secs} s"),
            Setting::FadeOpacity(percent) => format!("{percent}%"),
            Setting::DwellDelayMs(ms) => format!("{} s", ms as f32 / 1000.),
        }
    }

    fn is_selected(self, settings: &Settings) -> bool {
        match self {
            Setting::Suggestions(on) => settings.suggestions == on,
            Setting::FadeAfter(None) => !settings.fade.enabled,
            Setting::FadeAfter(Some(secs)) => {
                settings.fade.enabled && settings.fade.delay_secs == secs
            }
            Setting::FadeOpacity(percent) => settings.fade.opacity_percent == percent,
            Setting::DwellDelayMs(ms) => settings.dwell.delay_ms == ms,
        }
    }

    fn apply(self, settings: &mut Settings) {
        match self {
            Setting::Suggestions(on) => settings.suggestions = on,
            Setting::FadeAfter(None) => settings.fade.enabled = false,
            Setting::FadeAfter(Some(secs)) => {
                settings.fade.enabled = true;
                settings.fade.delay_secs = secs;
            }
            Setting::FadeOpacity(percent) => settings.fade.opacity_percent = percent,
            Setting::DwellDelayMs(ms) => settings.dwell.delay_ms = ms,
        }
    }
}

/// How often a pending dwell click is checked and its progress redrawn.
const DWELL_FRAME: Duration = Duration::from_millis(33);

impl KeyboardView {
    pub fn new(
        injector: Box<dyn Injector>,
        settings: Settings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        Self {
            layout: Layout::mac_us(),
            state: KeyboardState::new(),
            injector,
            dwell: Dwell::new(settings.dwell_config()),
            dwell_enabled: false,
            dwell_ticking: false,
            hovered: None,
            pointer: Point::default(),
            fade: Fade::new(settings.fade_config(), Instant::now()),
            fade_task: None,
            suggester: Suggester::new(),
            suggestions: Vec::new(),
            power: PowerMenu::Closed,
            options_open: false,
            settings,
            settings_path,
        }
    }

    /// The user did something on the panel: bring it back to full opacity
    /// and restart the inactivity timer.
    ///
    /// Not for config changes: `Fade::set_config` already counts as activity,
    /// so this would see an opaque panel and neither redraw nor reschedule.
    /// Those call `schedule_fade` and `cx.notify()` themselves.
    pub fn activity(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let faded = self.fade.opacity(now) < 1.;
        self.fade.activity(now);
        if faded {
            cx.notify();
        }
        // Mouse moves arrive hundreds of times a second. While a timer is
        // already waiting out the delay, let it wake at its old deadline
        // and wait out the rest then, rather than replacing it each time.
        if faded || self.fade_task.is_none() {
            self.schedule_fade(now, cx);
        }
    }

    fn schedule_fade(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(wait) = self.fade.next_change(now) else {
            self.fade_task = None;
            return;
        };
        self.fade_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                // One clock reading for both questions, so the last frame of
                // a fade can't be judged both "not started" and "settled".
                let now = Instant::now();
                // The wake may only be the end of a delay that activity
                // has since extended; redraw only when the panel is fading.
                if this.fade.opacity(now) < 1. {
                    cx.notify();
                }
                this.schedule_fade(now, cx);
            })
            .ok();
        }));
    }

    fn dwell_enabled(&self) -> bool {
        self.dwell_enabled
    }

    fn toggle_dwell(&mut self, cx: &mut Context<Self>) {
        self.activity(cx);
        self.dwell_enabled = !self.dwell_enabled;
        log::debug!("dwell {}", if self.dwell_enabled { "on" } else { "off" });
        if self.dwell_enabled {
            // The pointer is on the Dwell button that was just clicked; don't
            // let resting there click it straight back off.
            self.mark_dwell_clicked(Target::DwellToggle);
        } else {
            self.dwell.pointer_left();
        }
        cx.notify();
    }

    /// Starts a fresh rest on whatever is under the pointer.
    fn restart_dwell(&mut self, cx: &mut Context<Self>) {
        let position = (f32::from(self.pointer.x), f32::from(self.pointer.y));
        self.dwell
            .pointer_moved(position, self.hovered, Instant::now());
        self.start_dwell_timer(cx);
    }

    /// Runs the dwell timer until no click is pending any more.
    fn start_dwell_timer(&mut self, cx: &mut Context<Self>) {
        if self.dwell_ticking || !self.dwell.is_pending() {
            return;
        }
        self.dwell_ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DWELL_FRAME).await;
                match this.update(cx, |this, cx| this.dwell_tick(cx)) {
                    Ok(true) => {}
                    Ok(false) | Err(_) => break,
                }
            }
        })
        .detach();
    }

    /// Carries out a power action. With `LOSK_POWER_DRY_RUN` set it only
    /// logs the command, which keeps testing from powering the machine off.
    fn run_power_action(&mut self, action: PowerAction, cx: &mut Context<Self>) {
        // Nothing may stay held down across a lock or sleep, and the text
        // around the cursor is anyone's guess afterwards.
        let out = self.state.release_all();
        self.emit(out);
        self.edit_text(TextEffect::Reset);

        let (program, args) = action.command();
        if losk_core::power::dry_run(std::env::var_os("LOSK_POWER_DRY_RUN").as_deref()) {
            log::info!("dry run: {program} {}", args.join(" "));
            return;
        }
        // Off the UI thread: systemctl can wait on polkit or inhibitors.
        cx.background_executor()
            .spawn(async move {
                let output = std::process::Command::new(program)
                    .args(args)
                    // Never let it prompt on the terminal losk started from.
                    .stdin(std::process::Stdio::null())
                    .output();
                match output {
                    Ok(output) if output.status.success() => {}
                    Ok(output) => log::error!(
                        "{program} {} failed ({}): {}",
                        args.join(" "),
                        output.status,
                        String::from_utf8_lossy(&output.stderr).trim()
                    ),
                    Err(err) => log::error!("could not run {program}: {err}"),
                }
            })
            .detach();
    }

    /// A menu opened, closed or changed its buttons, so something new is
    /// under the pointer. Its buttons vanish without reporting hover lost,
    /// so forget them; and don't dwell-click whatever appeared under the
    /// still pointer (a key under Cancel or Done, Shut Down's confirm
    /// button) until the pointer moves.
    fn menu_changed(&mut self) {
        // Title bar buttons stay put, and gpui won't report hover on them
        // again until the pointer leaves, so keep that hover. Anything else
        // was just covered or uncovered.
        if !matches!(
            self.hovered,
            Some(Target::Close | Target::DwellToggle | Target::OptionsToggle)
        ) {
            self.hovered = None;
        }
        self.dwell
            .pause_at((f32::from(self.pointer.x), f32::from(self.pointer.y)));
    }

    /// Treats `target` as just clicked, so a dwell doesn't click it a second
    /// time. The target is passed in rather than read from `hovered`: gpui
    /// reports hover lost while the button is held if the pointer jitters,
    /// and hover back on the next frame.
    fn mark_dwell_clicked(&mut self, target: Target) {
        let position = (f32::from(self.pointer.x), f32::from(self.pointer.y));
        self.dwell
            .mark_clicked(position, Some(target), Instant::now());
    }

    /// `position` is where the pointer is now: gpui reports hover before
    /// the panel sees the move, so `self.pointer` may still be stale.
    fn set_hovered(
        &mut self,
        target: Target,
        hovered: bool,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.pointer = position;
        if hovered {
            self.hovered = Some(target);
        } else if self.hovered == Some(target) {
            self.hovered = None;
        }
        if self.dwell_enabled() {
            self.restart_dwell(cx);
            cx.notify();
        }
    }

    fn pointer_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.activity(cx);
        self.pointer = event.position;
        if self.dwell_enabled() {
            self.restart_dwell(cx);
        }
    }

    /// One frame of the dwell timer; returns whether it should keep running.
    fn dwell_tick(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(target) = self.dwell.tick(Instant::now()) {
            self.click(target, cx);
        }
        // Redraw the fill, or clear it once the click has fired.
        cx.notify();
        let pending = self.dwell_enabled && self.dwell.is_pending();
        self.dwell_ticking = pending;
        pending
    }

    /// A full click on a target, as made by dwelling on it.
    fn click(&mut self, target: Target, cx: &mut Context<Self>) {
        log::debug!("click {target:?}");
        match target {
            Target::Key(id) => {
                self.press(id, cx);
                self.release(id, cx);
            }
            Target::Close => Losk::hide(cx),
            Target::DwellToggle => self.toggle_dwell(cx),
            Target::Suggestion(i) => self.accept_suggestion(i, cx),
            Target::Power(action) => {
                self.activity(cx);
                if let Some(action) = self.power.choose(action) {
                    self.run_power_action(action, cx);
                }
                self.menu_changed();
                cx.notify();
            }
            Target::PowerCancel => {
                self.activity(cx);
                self.power.cancel();
                self.menu_changed();
                cx.notify();
            }
            Target::OptionsToggle => {
                self.activity(cx);
                self.options_open = !self.options_open;
                self.power.cancel();
                self.menu_changed();
                cx.notify();
            }
            Target::OptionsDone => {
                self.activity(cx);
                self.options_open = false;
                self.menu_changed();
                cx.notify();
            }
            Target::Setting(setting) => self.change_setting(setting, cx),
        }
    }

    fn any_menu_open(&self) -> bool {
        self.options_open || self.power.is_open()
    }

    /// Applies an Options choice right away and saves it.
    fn change_setting(&mut self, setting: Setting, cx: &mut Context<Self>) {
        setting.apply(&mut self.settings);
        self.dwell.set_config(self.settings.dwell_config());
        if self.dwell_enabled() {
            // A shorter delay must not fire the rest already on this button.
            self.mark_dwell_clicked(Target::Setting(setting));
        }
        // `set_config` restarts the inactivity timer itself, so reschedule
        // and redraw here rather than through `activity`.
        let now = Instant::now();
        self.fade.set_config(self.settings.fade_config(), now);
        self.schedule_fade(now, cx);
        self.edit_text(TextEffect::None);
        if let Some(path) = &self.settings_path
            && let Err(err) = self.settings.save(path)
        {
            log::error!("could not save {}: {err:#}", path.display());
        }
        cx.notify();
    }

    fn edit_text(&mut self, effect: TextEffect) {
        self.suggester.apply(effect);
        self.suggestions = if self.settings.suggestions {
            self.suggester.suggestions(SUGGESTIONS)
        } else {
            Vec::new()
        };
    }

    /// Types the rest of the `i`th suggestion and a space.
    fn accept_suggestion(&mut self, i: usize, cx: &mut Context<Self>) {
        self.activity(cx);
        let Some(word) = self.suggestions.get(i).cloned() else {
            return;
        };
        let rest = self.suggester.accept(&word);
        // The buttons disappear without reporting hover lost: forget them,
        // or a pending dwell would click a suggestion that is gone.
        self.suggestions.clear();
        if matches!(self.hovered, Some(Target::Suggestion(_))) {
            self.hovered = None;
            self.dwell.pointer_left();
        }
        let mut out = Vec::new();
        for c in rest.chars() {
            let Some((code, mut shift)) = self.layout.key_for_char(c) else {
                log::warn!("no key types {c:?}");
                continue;
            };
            // With caps lock on, shift gives lowercase letters.
            if c.is_alphabetic() && self.state.caps_lock() {
                shift = !shift;
            }
            if shift {
                out.push(Output::Key(KeyEvent::down(KeyCode::LEFTSHIFT)));
            }
            out.push(Output::Key(KeyEvent::down(code)));
            out.push(Output::Key(KeyEvent::up(code)));
            if shift {
                out.push(Output::Key(KeyEvent::up(KeyCode::LEFTSHIFT)));
            }
        }
        self.emit(out);
        cx.notify();
    }

    /// How far along a dwell click on `target` is, if one is pending.
    fn dwell_progress(&self, target: Target) -> Option<f32> {
        if !self.dwell_enabled() {
            return None;
        }
        match self.dwell.progress(Instant::now()) {
            Some((t, progress)) if *t == target => Some(progress),
            _ => None,
        }
    }

    /// The window size needed for the US layout.
    pub fn window_size() -> Size<Pixels> {
        let layout = Layout::mac_us();
        let rows: f32 = layout.rows.iter().map(|r| r.height).sum();
        size(
            theme::UNIT * ROW_UNITS + theme::PADDING * 2. + theme::BORDER * 2.,
            theme::UNIT * (rows + theme::SUGGESTION_ROW_UNITS)
                + theme::TITLE_BAR_HEIGHT
                + theme::TOP_PADDING
                + theme::PADDING
                + theme::BORDER * 2.,
        )
    }

    fn find(&self, id: &str) -> Option<Key> {
        self.layout.key(id).copied()
    }

    fn press(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.activity(cx);
        if let Some(key) = self.find(id) {
            let effect = self.state.text_effect(&key);
            self.edit_text(effect);
            let out = self.state.press(&key);
            // Mark first: a key that opens a menu pauses dwelling, and that
            // pause must be the last word on what is under the pointer.
            if self.dwell_enabled() {
                self.mark_dwell_clicked(Target::Key(id));
            }
            self.emit(out);
            cx.notify();
        }
    }

    fn release(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if let Some(key) = self.find(id) {
            let out = self.state.release(&key);
            if !out.is_empty() {
                self.activity(cx);
                self.emit(out);
                cx.notify();
            }
        }
    }

    /// Called when the panel hides: lets go of every held key, forgets the
    /// pointer so a stale dwell can't fire when the panel comes back, and
    /// stops the fade timer (`activity` restarts it on the next show).
    pub fn release_all(&mut self, cx: &mut Context<Self>) {
        self.fade_task = None;
        // The panel comes back on the keys, not on a forgotten menu.
        self.power.cancel();
        self.options_open = false;
        self.hovered = None;
        self.dwell.pointer_left();
        // The user is going elsewhere; the cursor may not stay put.
        self.edit_text(TextEffect::Reset);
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
                Output::Power => {
                    self.power.toggle();
                    self.options_open = false;
                    self.menu_changed();
                }
            }
        }
    }

    /// A key's fill and outline: held keys light up, latched modifiers get
    /// a white outline and locked ones turn blue.
    fn key_colors(&self, key: &Key) -> (gpui::Rgba, gpui::Rgba) {
        if let KeyAction::Modifier(m, side) = key.action
            && self.state.modifier_key_active(m, side)
        {
            return match self.state.modifier(m) {
                ModState::Locked => (theme::key_locked(), theme::key_locked_border()),
                _ => (theme::key_latched(), theme::key_latched_border()),
            };
        }
        if self.state.is_held(key) {
            (theme::key_pressed(), theme::key_border())
        } else {
            (theme::key(), theme::key_border())
        }
    }

    /// The text or icon on a key face, centred like on the Accessibility
    /// Keyboard. Number and symbol keys show their shifted character small
    /// in the top-left corner.
    fn render_label(&self, key: &Key, face: &KeyFace) -> AnyElement {
        let icon = |path: &'static str, size: Pixels| {
            svg()
                .path(path)
                .size(size)
                .flex_shrink_0()
                .text_color(theme::text())
                .into_any_element()
        };
        let text = |label: &str, size: Pixels| {
            div()
                .text_size(size)
                .line_height(relative(1.))
                .text_color(theme::text())
                .child(label.to_owned())
                .into_any_element()
        };
        match key.action {
            KeyAction::Char { .. } => match &face.secondary {
                Some(shifted) => div()
                    .size_full()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .top(px(4.))
                            .left(px(6.))
                            .child(text(shifted, px(12.))),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(6.))
                            .right(px(8.))
                            .child(text(&face.primary, px(19.))),
                    )
                    .into_any_element(),
                None => text(&face.primary, px(21.)),
            },
            KeyAction::Named { .. } => match assets::label_icon(&face.primary) {
                Some(path) if face.primary.chars().count() == 1 => icon(path, px(13.)),
                Some(path) => icon(path, px(22.)),
                // With fn, the half-height arrows read home, end, pg up
                // and pg dn: one small size so they match each other.
                None if is_arrow(key) => text(&face.primary, px(11.)),
                None => text(&face.primary, fit_text(&face.primary, key.width)),
            },
            KeyAction::Modifier(m, _) => match assets::modifier_icon(m) {
                Some(path) => icon(path, px(21.)),
                None => text(&face.primary, px(19.)),
            },
            KeyAction::CapsLock => icon(assets::CAPS_LOCK_ICON, px(22.)),
            // The icon shows the default meaning; with fn the key reads F<n>.
            KeyAction::Function { control, .. } if face.secondary.is_some() => {
                icon(assets::control_icon(control), px(19.))
            }
            KeyAction::Function { .. } => text(&face.primary, px(15.)),
            KeyAction::Power => icon(assets::POWER_ICON, px(18.)),
        }
    }

    fn render_key(&self, key: &Key, cx: &mut Context<Self>) -> AnyElement {
        let id = key.id;
        let face = self.state.face(key);
        let (bg, border) = self.key_colors(key);
        let label = self.render_label(key, &face);
        let mut face_el = div()
            .id(id)
            .relative()
            .size_full()
            .rounded(theme::KEY_RADIUS)
            .bg(bg)
            .border(theme::KEY_BORDER)
            .border_color(border)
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
            .items_center()
            .justify_center()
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
            )
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                this.set_hovered(Target::Key(id), *hovered, window.mouse_position(), cx)
            }));
        if let Some(progress) = self.dwell_progress(Target::Key(id)) {
            face_el = face_el.child(dwell_fill(progress));
        }
        if matches!(key.action, KeyAction::CapsLock) && self.state.caps_lock() {
            face_el = face_el.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left(px(7.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme::caps_light()),
            );
        }
        face_el.child(label).into_any_element()
    }

    fn render_cell(&self, cell: &Cell, cx: &mut Context<Self>) -> AnyElement {
        let width = theme::UNIT * cell.width();
        let gap = theme::GAP / 2.;
        let slot = div().w(width).h_full().p(gap);
        match cell {
            Cell::Single(key) => slot.child(self.render_key(key, cx)),
            // Laid out like the bottom half of a stacked pair, so the low
            // arrows line up with the down arrow beside them.
            Cell::Low(key) => slot.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(div().flex_1())
                    .child(div().flex_1().min_h_0().child(self.render_key(key, cx))),
            ),
            Cell::Stacked { top, bottom } => slot.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(div().flex_1().min_h_0().child(self.render_key(top, cx)))
                    .child(div().flex_1().min_h_0().child(self.render_key(bottom, cx))),
            ),
        }
        .into_any_element()
    }

    /// The title bar: close on the left, the title in the middle, and the
    /// Dwell and Panel Options buttons on the right.
    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let close = self.title_button(Target::Close, "close", assets::CLOSE_ICON, false, cx);
        let dwell = self.title_button(
            Target::DwellToggle,
            "dwell",
            assets::DWELL_ICON,
            self.dwell_enabled(),
            cx,
        );
        let options = self.title_button(
            Target::OptionsToggle,
            "options",
            assets::MORE_ICON,
            self.options_open,
            cx,
        );
        div()
            .relative()
            .h(theme::TITLE_BAR_HEIGHT)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .child(
                // Centred on the whole bar, whatever sits on either side.
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::text())
                    .child("Keyboard"),
            )
            .child(close)
            .child(div().flex().gap(px(4.)).child(dwell).child(options))
    }

    /// Completions for the word being typed, in a row of their own above
    /// the keys. The row keeps its height when empty so the keys stay put.
    fn render_suggestions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Typing stays out of reach while a menu covers the keys.
        let shown = if self.any_menu_open() {
            &[][..]
        } else {
            &self.suggestions[..]
        };
        let buttons = shown.iter().enumerate().map(|(i, word)| {
            let target = Target::Suggestion(i);
            div()
                .id(("suggestion", i))
                .relative()
                .h_full()
                .min_w(theme::UNIT * 1.5)
                // Learned words can be long: shrink and cut them short
                // rather than push the other suggestions out of view.
                .flex_shrink(1.)
                .px(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::KEY_RADIUS)
                .overflow_hidden()
                .bg(theme::key())
                .border(theme::KEY_BORDER)
                .border_color(theme::key_border())
                .hover(|s| s.bg(theme::key_hover()))
                .text_size(px(15.))
                .text_color(theme::text())
                .child(div().truncate().child(word.clone()))
                .on_click(cx.listener(move |this, _, _, cx| this.click(target, cx)))
                .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                    this.set_hovered(target, *hovered, window.mouse_position(), cx)
                }))
                .children(self.dwell_progress(target).map(dwell_fill))
        });
        div()
            .h(theme::UNIT * theme::SUGGESTION_ROW_UNITS)
            .flex_shrink_0()
            .p(theme::GAP / 2.)
            .flex()
            .gap(theme::GAP)
            .overflow_hidden()
            .children(buttons)
    }
}

impl KeyboardView {
    /// The power key's menu, drawn over the keys: the actions, or a
    /// question before restarting or shutting down.
    fn render_power_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |target: Target, label: &'static str, this: &Self, cx: &mut Context<Self>| {
            // Separate ids per view: gpui keeps hover state per id, and a
            // confirm button reusing the menu button's id under a still
            // pointer would never report hover, so dwell could not reach it.
            let view = match this.power {
                PowerMenu::Confirm(_) => "confirm",
                _ => "menu",
            };
            let id = match target {
                Target::Power(action) => format!("power-{view}-{}", action.label()),
                _ => format!("power-{view}-cancel"),
            };
            let style = match (target, this.power) {
                // The button that actually ends the session stands out.
                (Target::Power(_), PowerMenu::Confirm(_)) => ButtonStyle::Danger,
                _ => ButtonStyle::Normal,
            };
            this.menu_button(target, id.into(), label.into(), style, cx)
        };
        let (title, actions): (&str, Vec<PowerAction>) = match self.power {
            PowerMenu::Confirm(action) => (action.question(), vec![action]),
            _ => (
                "What do you want your computer to do?",
                PowerAction::ALL.to_vec(),
            ),
        };
        let actions: Vec<_> = actions
            .into_iter()
            .map(|action| button(Target::Power(action), action.label(), self, cx))
            .collect();

        self.menu_overlay(cx)
            .gap(px(14.))
            .child(menu_title(title))
            .child(div().flex().gap(theme::GAP * 2.).children(actions))
            // Cancel on a row of its own, away from Shut Down.
            .child(button(Target::PowerCancel, "Cancel", self, cx))
    }

    /// The opaque backdrop of a menu over the suggestions and keys.
    fn menu_overlay(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .rounded(theme::KEY_RADIUS)
            .bg(theme::panel())
            // Keep clicks and hovers from reaching the keys underneath.
            .occlude()
            // Occluding also hides the pointer from the panel's own move
            // handler, which dwell drift and fade activity rely on.
            .on_mouse_move(cx.listener(|this, event, _, cx| this.pointer_moved(event, cx)))
    }

    /// A button in a menu, outlined like a key.
    fn menu_button(
        &self,
        target: Target,
        id: gpui::ElementId,
        label: SharedString,
        style: ButtonStyle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (bg, border, hover) = match style {
            ButtonStyle::Normal => (theme::key(), theme::key_border(), theme::key_hover()),
            ButtonStyle::Selected => (
                theme::key_locked(),
                theme::key_locked_border(),
                theme::key_locked(),
            ),
            ButtonStyle::Danger => (
                theme::danger(),
                theme::danger_border(),
                theme::danger_hover(),
            ),
        };
        div()
            .id(id)
            .relative()
            .h(theme::UNIT * 0.8)
            .min_w(theme::UNIT * 1.6)
            .px(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::KEY_RADIUS)
            .overflow_hidden()
            .bg(bg)
            .border(theme::KEY_BORDER)
            .border_color(border)
            .hover(move |s| s.bg(hover))
            .text_size(px(15.))
            .text_color(theme::text())
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.click(target, cx)))
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                this.set_hovered(target, *hovered, window.mouse_position(), cx)
            }))
            .children(self.dwell_progress(target).map(dwell_fill))
            .into_any_element()
    }

    /// The Options menu, drawn over the keys.
    fn render_options_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = Setting::ROWS
            .iter()
            .map(|(label, choices)| {
                let buttons: Vec<AnyElement> = choices
                    .iter()
                    .map(|choice| {
                        let target = Target::Setting(*choice);
                        let style = if choice.is_selected(&self.settings) {
                            ButtonStyle::Selected
                        } else {
                            ButtonStyle::Normal
                        };
                        let id = format!("options-{target:?}").into();
                        self.menu_button(target, id, choice.label().into(), style, cx)
                    })
                    .collect();
                div()
                    .flex()
                    .items_center()
                    .gap(theme::GAP)
                    .child(
                        div()
                            .w(px(190.))
                            .text_size(px(15.))
                            .text_color(theme::text())
                            .child(*label),
                    )
                    .children(buttons)
                    .into_any_element()
            })
            .collect();
        self.menu_overlay(cx)
            .gap(theme::GAP * 2.)
            .child(menu_title("Panel Options"))
            .child(div().flex().flex_col().gap(theme::GAP).children(rows))
            .child(self.menu_button(
                Target::OptionsDone,
                "options-done".into(),
                "Done".into(),
                ButtonStyle::Normal,
                cx,
            ))
    }

    /// A borderless icon button in the title bar, lit while `on`.
    fn title_button(
        &self,
        target: Target,
        id: &'static str,
        icon: &'static str,
        on: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(id)
            .flex_shrink_0()
            .relative()
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .overflow_hidden()
            .when(on, |button| button.bg(theme::key_locked()))
            .when(!on, |button| {
                button.hover(|s| s.bg(theme::title_button_hover()))
            })
            // The dwell fill rises behind the icon.
            .children(self.dwell_progress(target).map(dwell_fill))
            .child(svg().path(icon).size(px(16.)).text_color(theme::text()))
            .on_click(cx.listener(move |this, _, _, cx| this.click(target, cx)))
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                this.set_hovered(target, *hovered, window.mouse_position(), cx)
            }))
    }
}

/// How a menu button is drawn.
#[derive(Copy, Clone)]
enum ButtonStyle {
    Normal,
    /// The current choice of a setting.
    Selected,
    /// Carries out something drastic, like shutting down.
    Danger,
}

/// The heading of a menu.
fn menu_title(title: &'static str) -> impl IntoElement {
    div()
        .text_size(px(16.))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(theme::text())
        .child(title)
}

/// A translucent fill rising from the bottom of a target as a dwell click
/// approaches.
fn dwell_fill(progress: f32) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(relative(progress))
        .bg(theme::dwell_fill())
}

impl Render for KeyboardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = self
            .layout
            .rows
            .iter()
            .map(|row| {
                let cells: Vec<AnyElement> = row
                    .cells
                    .iter()
                    .map(|cell| self.render_cell(cell, cx))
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
            .px(theme::PADDING)
            .pb(theme::PADDING)
            .pt(theme::TOP_PADDING)
            .bg(theme::panel())
            .border_1()
            .border_color(theme::panel_border())
            .rounded(theme::PANEL_RADIUS)
            .opacity(self.fade.opacity(Instant::now()))
            .on_mouse_move(cx.listener(|this, event, _, cx| this.pointer_moved(event, cx)))
            .child(self.render_title_bar(cx))
            .child(
                // Menus cover the suggestions and the keys, but not the
                // title bar and its buttons.
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(self.render_suggestions(cx))
                    .children(rows)
                    .when(self.power.is_open(), |keys| {
                        keys.child(self.render_power_menu(cx))
                    })
                    .when(self.options_open, |keys| {
                        keys.child(self.render_options_menu(cx))
                    }),
            )
    }
}

/// Whether `key` is one of the half-height arrow keys.
fn is_arrow(key: &Key) -> bool {
    matches!(
        key.action,
        KeyAction::Named {
            code: KeyCode::LEFT | KeyCode::RIGHT | KeyCode::UP | KeyCode::DOWN,
            ..
        }
    )
}

/// A label size that fits `text` on one line of a key `width` units wide.
fn fit_text(text: &str, width: f32) -> Pixels {
    /// Average advance of a lowercase sans-serif glyph, in ems.
    const EM_PER_CHAR: f32 = 0.63;
    const MAX: f32 = 14.;
    let available = f32::from(theme::UNIT * width - theme::GAP - px(10.));
    let chars = text.chars().count().max(1) as f32;
    px((available / (chars * EM_PER_CHAR)).min(MAX))
}
