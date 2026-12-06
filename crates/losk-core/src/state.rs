//! The keyboard state machine: sticky modifiers, caps lock and the `fn`
//! layer. It turns key presses on the on-screen keyboard into evdev events.

use std::collections::BTreeMap;

use crate::KeyCode;
use crate::key::{Key, KeyAction, Modifier, Side, SystemControl};
use crate::suggest::TextEffect;

/// The state of a sticky modifier.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ModState {
    #[default]
    Off,
    /// Applies to the next key press, then turns off.
    Latched,
    /// Applies to every key press until the modifier is clicked again.
    Locked,
}

/// A key event to inject into the system.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub pressed: bool,
}

impl KeyEvent {
    pub fn down(code: KeyCode) -> Self {
        Self {
            code,
            pressed: true,
        }
    }

    pub fn up(code: KeyCode) -> Self {
        Self {
            code,
            pressed: false,
        }
    }
}

/// Something the app has to do in response to a press.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// Inject a key event.
    Key(KeyEvent),
    /// The power key was pressed; the app shows its power menu.
    Power,
}

/// The text printed on a key face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyFace {
    pub primary: String,
    /// A smaller second line (the shifted symbol, the F-key number…).
    pub secondary: Option<String>,
}

impl KeyFace {
    fn one(primary: impl Into<String>) -> Self {
        Self {
            primary: primary.into(),
            secondary: None,
        }
    }

    fn two(primary: impl Into<String>, secondary: impl Into<String>) -> Self {
        Self {
            primary: primary.into(),
            secondary: Some(secondary.into()),
        }
    }
}

/// Live state of the on-screen keyboard.
#[derive(Clone, Debug, Default)]
pub struct KeyboardState {
    modifiers: BTreeMap<Modifier, (ModState, Side)>,
    caps_lock: bool,
    /// Keys that are held down, with the events owed on release.
    held: BTreeMap<&'static str, Vec<KeyEvent>>,
}

impl KeyboardState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn modifier(&self, m: Modifier) -> ModState {
        self.modifiers.get(&m).map_or(ModState::Off, |(s, _)| *s)
    }

    /// Whether the given modifier key (including its side) is lit.
    pub fn modifier_key_active(&self, m: Modifier, side: Side) -> bool {
        matches!(self.modifiers.get(&m), Some((s, sd)) if *s != ModState::Off && *sd == side)
    }

    pub fn caps_lock(&self) -> bool {
        self.caps_lock
    }

    /// Syncs caps lock with the system state (for example from the seat's
    /// modifier event).
    pub fn set_caps_lock(&mut self, on: bool) {
        self.caps_lock = on;
    }

    pub fn is_held(&self, key: &Key) -> bool {
        self.held.contains_key(key.id)
    }

    fn active(&self, m: Modifier) -> bool {
        self.modifier(m) != ModState::Off
    }

    /// Handles the pointer going down on `key`.
    pub fn press(&mut self, key: &Key) -> Vec<Output> {
        if self.held.contains_key(key.id) {
            return Vec::new();
        }
        let code = match key.action {
            KeyAction::Modifier(m, side) => {
                self.cycle_modifier(m, side);
                return Vec::new();
            }
            KeyAction::Power => return vec![Output::Power],
            KeyAction::CapsLock => {
                self.caps_lock = !self.caps_lock;
                self.held
                    .insert(key.id, vec![KeyEvent::up(KeyCode::CAPSLOCK)]);
                return vec![Output::Key(KeyEvent::down(KeyCode::CAPSLOCK))];
            }
            KeyAction::Char { code, .. } => code,
            KeyAction::Named { code, .. } => self.fn_translate(code),
            KeyAction::Function { n, control } => {
                if self.active(Modifier::Fn) {
                    KeyCode::function(n).unwrap_or(control.code())
                } else {
                    control.code()
                }
            }
        };

        let mut down = Vec::new();
        let mut up = vec![KeyEvent::up(code)];
        for (m, (state, side)) in &self.modifiers {
            if *state == ModState::Off {
                continue;
            }
            if let Some(mod_code) = modifier_code(*m, *side) {
                down.push(KeyEvent::down(mod_code));
                up.push(KeyEvent::up(mod_code));
            }
        }
        down.push(KeyEvent::down(code));
        self.held.insert(key.id, up);
        // Latched modifiers are used up by this key.
        self.modifiers.retain(|_, (s, _)| *s == ModState::Locked);
        down.into_iter().map(Output::Key).collect()
    }

    /// Handles the pointer going up on `key` (or leaving it while down).
    pub fn release(&mut self, key: &Key) -> Vec<Output> {
        let Some(events) = self.held.remove(key.id) else {
            return Vec::new();
        };
        events.into_iter().map(Output::Key).collect()
    }

    /// Releases every held key, e.g. when the keyboard is hidden.
    pub fn release_all(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.held)
            .into_values()
            .flatten()
            .map(Output::Key)
            .collect()
    }

    /// Off → latched → locked → off. Clicking the other side's key moves
    /// the modifier to that side without changing its state.
    fn cycle_modifier(&mut self, m: Modifier, side: Side) {
        let next = match self.modifiers.get(&m) {
            None => ModState::Latched,
            Some((s, old_side)) if *old_side != side => *s,
            Some((ModState::Off, _)) => ModState::Latched,
            Some((ModState::Latched, _)) => ModState::Locked,
            Some((ModState::Locked, _)) => ModState::Off,
        };
        if next == ModState::Off {
            self.modifiers.remove(&m);
        } else {
            self.modifiers.insert(m, (next, side));
        }
    }

    /// With fn held the arrows become page navigation and delete becomes
    /// forward delete, like on a Mac.
    fn fn_translate(&self, code: KeyCode) -> KeyCode {
        if !self.active(Modifier::Fn) {
            return code;
        }
        match code {
            KeyCode::LEFT => KeyCode::HOME,
            KeyCode::RIGHT => KeyCode::END,
            KeyCode::UP => KeyCode::PAGEUP,
            KeyCode::DOWN => KeyCode::PAGEDOWN,
            KeyCode::BACKSPACE => KeyCode::DELETE,
            other => other,
        }
    }

    /// What pressing `key` now would do to the text being typed. Call it
    /// before [`press`](Self::press), which uses up latched modifiers.
    pub fn text_effect(&self, key: &Key) -> TextEffect {
        // `press` ignores a key that is already down.
        if self.is_held(key) {
            return TextEffect::None;
        }
        let shortcut = [Modifier::Control, Modifier::Option, Modifier::Command]
            .into_iter()
            .any(|m| self.active(m));
        match key.action {
            // These type nothing, with or without Command and friends.
            KeyAction::Modifier(..) | KeyAction::CapsLock | KeyAction::Power => TextEffect::None,
            _ if shortcut => TextEffect::Reset,
            KeyAction::Char { base, shifted, .. } => {
                let letter = base.chars().all(char::is_alphabetic);
                let upper = if letter {
                    self.active(Modifier::Shift) != self.caps_lock
                } else {
                    self.active(Modifier::Shift)
                };
                let text = if upper { shifted } else { base };
                text.chars()
                    .next()
                    .map_or(TextEffect::None, TextEffect::Char)
            }
            KeyAction::Named { code, .. } => match self.fn_translate(code) {
                KeyCode::SPACE | KeyCode::ENTER | KeyCode::TAB => TextEffect::WordBreak,
                KeyCode::BACKSPACE => TextEffect::Backspace,
                _ => TextEffect::Reset,
            },
            // F1–F12 (with fn) can do anything in the focused app, and
            // Mission Control and Launchpad can move focus elsewhere.
            KeyAction::Function { control, .. }
                if self.active(Modifier::Fn)
                    || matches!(
                        control,
                        SystemControl::MissionControl | SystemControl::Launchpad
                    ) =>
            {
                TextEffect::Reset
            }
            // Brightness, media and volume keys.
            KeyAction::Function { .. } => TextEffect::None,
        }
    }

    /// What to print on `key` in the current state.
    pub fn face(&self, key: &Key) -> KeyFace {
        let shift = self.active(Modifier::Shift);
        let fn_on = self.active(Modifier::Fn);
        match key.action {
            KeyAction::Char { base, shifted, .. } => {
                let letter = base.chars().all(char::is_alphabetic);
                if letter {
                    if shift != self.caps_lock {
                        KeyFace::one(shifted)
                    } else {
                        KeyFace::one(base)
                    }
                } else if shift {
                    KeyFace::one(shifted)
                } else {
                    KeyFace::two(base, shifted)
                }
            }
            KeyAction::Named { code, label } => {
                let label = match (fn_on, self.fn_translate(code)) {
                    (true, KeyCode::HOME) => "home",
                    (true, KeyCode::END) => "end",
                    (true, KeyCode::PAGEUP) => "pg up",
                    (true, KeyCode::PAGEDOWN) => "pg dn",
                    (true, KeyCode::DELETE) => "del ⌦",
                    _ => label,
                };
                KeyFace::one(label)
            }
            KeyAction::Modifier(m, _) => match m {
                Modifier::Fn => KeyFace::one("fn"),
                // The symbol is the small line above the name.
                _ => KeyFace::two(m.name(), m.symbol()),
            },
            KeyAction::CapsLock => KeyFace::one("caps lock"),
            KeyAction::Function { n, control } => {
                if fn_on {
                    KeyFace::one(format!("F{n}"))
                } else {
                    KeyFace::two(control.glyph(), format!("F{n}"))
                }
            }
            KeyAction::Power => KeyFace::one("⏻"),
        }
    }
}

fn modifier_code(m: Modifier, side: Side) -> Option<KeyCode> {
    use Side::*;
    Some(match (m, side) {
        (Modifier::Shift, Left) => KeyCode::LEFTSHIFT,
        (Modifier::Shift, Right) => KeyCode::RIGHTSHIFT,
        (Modifier::Control, Left) => KeyCode::LEFTCTRL,
        (Modifier::Control, Right) => KeyCode::RIGHTCTRL,
        (Modifier::Option, Left) => KeyCode::LEFTALT,
        (Modifier::Option, Right) => KeyCode::RIGHTALT,
        (Modifier::Command, Left) => KeyCode::LEFTMETA,
        (Modifier::Command, Right) => KeyCode::RIGHTMETA,
        (Modifier::Fn, _) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Layout;

    fn keys(out: &[Output]) -> Vec<(u16, bool)> {
        out.iter()
            .map(|o| match o {
                Output::Key(e) => (e.code.0, e.pressed),
                Output::Power => (u16::MAX, true),
            })
            .collect()
    }

    fn tap(state: &mut KeyboardState, layout: &Layout, id: &str) -> Vec<(u16, bool)> {
        let key = layout.key(id).unwrap();
        let mut out = state.press(key);
        out.extend(state.release(key));
        keys(&out)
    }

    #[test]
    fn plain_key_is_down_then_up() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        assert_eq!(tap(&mut s, &layout, "a"), vec![(30, true), (30, false)]);
    }

    #[test]
    fn latched_modifier_wraps_the_next_key_only() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        assert!(tap(&mut s, &layout, "lshift").is_empty());
        assert_eq!(s.modifier(Modifier::Shift), ModState::Latched);
        assert_eq!(
            tap(&mut s, &layout, "a"),
            vec![(42, true), (30, true), (30, false), (42, false)]
        );
        assert_eq!(s.modifier(Modifier::Shift), ModState::Off);
        assert_eq!(tap(&mut s, &layout, "a"), vec![(30, true), (30, false)]);
    }

    #[test]
    fn second_click_locks_and_third_unlocks() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        tap(&mut s, &layout, "lcommand");
        tap(&mut s, &layout, "lcommand");
        assert_eq!(s.modifier(Modifier::Command), ModState::Locked);
        for _ in 0..2 {
            assert_eq!(
                tap(&mut s, &layout, "c"),
                vec![(125, true), (46, true), (46, false), (125, false)]
            );
        }
        tap(&mut s, &layout, "lcommand");
        assert_eq!(s.modifier(Modifier::Command), ModState::Off);
    }

    #[test]
    fn right_side_modifiers_send_right_codes() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        tap(&mut s, &layout, "roption");
        assert!(s.modifier_key_active(Modifier::Option, Side::Right));
        assert!(!s.modifier_key_active(Modifier::Option, Side::Left));
        assert_eq!(
            tap(&mut s, &layout, "e"),
            vec![(100, true), (18, true), (18, false), (100, false)]
        );
    }

    #[test]
    fn function_row_sends_controls_unless_fn_is_active() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        assert_eq!(tap(&mut s, &layout, "f12"), vec![(115, true), (115, false)]);
        tap(&mut s, &layout, "fn");
        // fn itself is never sent to the system.
        assert_eq!(tap(&mut s, &layout, "f12"), vec![(88, true), (88, false)]);
        assert_eq!(s.modifier(Modifier::Fn), ModState::Off);
    }

    #[test]
    fn fn_turns_arrows_into_page_navigation() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        tap(&mut s, &layout, "fn");
        tap(&mut s, &layout, "fn");
        assert_eq!(
            tap(&mut s, &layout, "left"),
            vec![(102, true), (102, false)]
        );
        assert_eq!(tap(&mut s, &layout, "up"), vec![(104, true), (104, false)]);
        assert_eq!(
            tap(&mut s, &layout, "delete"),
            vec![(111, true), (111, false)]
        );
    }

    #[test]
    fn caps_lock_toggles_and_keeps_latched_modifiers() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        tap(&mut s, &layout, "lshift");
        assert_eq!(
            tap(&mut s, &layout, "capslock"),
            vec![(58, true), (58, false)]
        );
        assert!(s.caps_lock());
        assert_eq!(s.modifier(Modifier::Shift), ModState::Latched);
        tap(&mut s, &layout, "capslock");
        assert!(!s.caps_lock());
    }

    #[test]
    fn power_is_handled_by_the_app() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let out = s.press(layout.key("power").unwrap());
        assert_eq!(out, vec![Output::Power]);
        assert!(s.release(layout.key("power").unwrap()).is_empty());
    }

    #[test]
    fn release_uses_the_modifiers_from_press_time() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let a = layout.key("a").unwrap();
        tap(&mut s, &layout, "lcontrol");
        let down = keys(&s.press(a));
        assert_eq!(down, vec![(29, true), (30, true)]);
        // Clicking another modifier while `a` is held must not change what
        // gets released.
        s.press(layout.key("lshift").unwrap());
        assert_eq!(keys(&s.release(a)), vec![(30, false), (29, false)]);
        // Shift was latched after `a` went down, so it is still pending.
        assert_eq!(s.modifier(Modifier::Shift), ModState::Latched);
        assert_eq!(s.modifier(Modifier::Control), ModState::Off);
    }

    #[test]
    fn latched_modifier_applies_to_one_overlapping_key_only() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        tap(&mut s, &layout, "lshift");
        assert_eq!(
            keys(&s.press(layout.key("a").unwrap())),
            vec![(42, true), (30, true)]
        );
        assert_eq!(keys(&s.press(layout.key("b").unwrap())), vec![(48, true)]);
    }

    #[test]
    fn release_all_lets_go_of_held_keys() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        s.press(layout.key("a").unwrap());
        assert_eq!(keys(&s.release_all()), vec![(30, false)]);
        assert!(s.release_all().is_empty());
    }

    #[test]
    fn double_press_without_release_is_ignored() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let a = layout.key("a").unwrap();
        assert_eq!(s.press(a).len(), 1);
        assert!(s.press(a).is_empty());
    }

    #[test]
    fn text_effects_follow_modifiers() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let effect = |s: &KeyboardState, id| s.text_effect(layout.key(id).unwrap());
        assert_eq!(effect(&s, "a"), TextEffect::Char('a'));
        assert_eq!(effect(&s, "1"), TextEffect::Char('1'));
        assert_eq!(effect(&s, "space"), TextEffect::WordBreak);
        assert_eq!(effect(&s, "delete"), TextEffect::Backspace);
        assert_eq!(effect(&s, "left"), TextEffect::Reset);
        assert_eq!(effect(&s, "lshift"), TextEffect::None);
        tap(&mut s, &layout, "lshift");
        assert_eq!(effect(&s, "a"), TextEffect::Char('A'));
        assert_eq!(effect(&s, "1"), TextEffect::Char('!'));
        tap(&mut s, &layout, "a");
        tap(&mut s, &layout, "capslock");
        assert_eq!(effect(&s, "a"), TextEffect::Char('A'));
        tap(&mut s, &layout, "fn");
        // fn + delete is forward delete: the cursor's word is unknown.
        assert_eq!(effect(&s, "delete"), TextEffect::Reset);
        tap(&mut s, &layout, "left");
        tap(&mut s, &layout, "lcommand");
        assert_eq!(effect(&s, "a"), TextEffect::Reset);
    }

    #[test]
    fn modifiers_never_touch_the_text() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let effect = |s: &KeyboardState, id| s.text_effect(layout.key(id).unwrap());
        tap(&mut s, &layout, "lcommand");
        // Changing modifiers while Command is latched types nothing.
        for id in [
            "lcommand", "lshift", "loption", "lcontrol", "fn", "capslock", "power",
        ] {
            assert_eq!(effect(&s, id), TextEffect::None, "{id}");
        }
        assert_eq!(effect(&s, "space"), TextEffect::Reset);
    }

    #[test]
    fn a_held_key_types_nothing_more() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let a = layout.key("a").unwrap();
        s.press(a);
        assert_eq!(s.text_effect(a), TextEffect::None);
        s.release(a);
        assert_eq!(s.text_effect(a), TextEffect::Char('a'));
    }

    #[test]
    fn function_keys_reset_only_when_they_may_act() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let effect = |s: &KeyboardState, id| s.text_effect(layout.key(id).unwrap());
        // F1 is brightness, F3 Mission Control.
        assert_eq!(effect(&s, "f1"), TextEffect::None);
        assert_eq!(effect(&s, "f3"), TextEffect::Reset);
        tap(&mut s, &layout, "fn");
        assert_eq!(effect(&s, "f1"), TextEffect::Reset);
    }

    #[test]
    fn faces_follow_shift_caps_and_fn() {
        let layout = Layout::mac_us();
        let mut s = KeyboardState::new();
        let face = |s: &KeyboardState, id| s.face(layout.key(id).unwrap());
        assert_eq!(face(&s, "a").primary, "a");
        assert_eq!(face(&s, "1"), KeyFace::two("1", "!"));
        assert_eq!(face(&s, "f1").secondary.as_deref(), Some("F1"));
        tap(&mut s, &layout, "lshift");
        assert_eq!(face(&s, "a").primary, "A");
        assert_eq!(face(&s, "1"), KeyFace::one("!"));
        tap(&mut s, &layout, "a");
        tap(&mut s, &layout, "capslock");
        assert_eq!(face(&s, "a").primary, "A");
        assert_eq!(face(&s, "1"), KeyFace::two("1", "!"));
        tap(&mut s, &layout, "fn");
        assert_eq!(face(&s, "f1"), KeyFace::one("F1"));
        assert_eq!(face(&s, "left").primary, "home");
    }
}
