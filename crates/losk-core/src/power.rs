//! The power key's menu, like the dialog the Mac power key opens.

/// Something the power menu can do.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PowerAction {
    Lock,
    Sleep,
    Restart,
    ShutDown,
}

impl PowerAction {
    /// Menu order, left to right.
    pub const ALL: [PowerAction; 4] = [
        PowerAction::Lock,
        PowerAction::Sleep,
        PowerAction::Restart,
        PowerAction::ShutDown,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PowerAction::Lock => "Lock",
            PowerAction::Sleep => "Sleep",
            PowerAction::Restart => "Restart",
            PowerAction::ShutDown => "Shut Down",
        }
    }

    /// Whether the action ends the session. Like macOS, the menu asks
    /// before restarting or shutting down: unlike Lock and Sleep, they
    /// close every app, unsaved work included.
    pub fn needs_confirmation(self) -> bool {
        matches!(self, PowerAction::Restart | PowerAction::ShutDown)
    }

    /// The confirmation question for an action that needs one.
    pub fn question(self) -> &'static str {
        match self {
            PowerAction::Restart => "Restart your computer now?",
            PowerAction::ShutDown => "Shut down your computer now?",
            PowerAction::Lock | PowerAction::Sleep => "",
        }
    }

    /// The program and arguments that carry the action out through
    /// systemd-logind.
    pub fn command(self) -> (&'static str, &'static [&'static str]) {
        match self {
            PowerAction::Lock => ("loginctl", &["lock-session"]),
            PowerAction::Sleep => ("systemctl", &["suspend"]),
            PowerAction::Restart => ("systemctl", &["reboot"]),
            PowerAction::ShutDown => ("systemctl", &["poweroff"]),
        }
    }
}

/// Where the power menu is: closed, showing the actions, or asking to
/// confirm one.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum PowerMenu {
    #[default]
    Closed,
    Open,
    Confirm(PowerAction),
}

impl PowerMenu {
    pub fn is_open(self) -> bool {
        self != PowerMenu::Closed
    }

    /// The power key: opens the menu, or closes it if it is open.
    pub fn toggle(&mut self) {
        *self = if self.is_open() {
            PowerMenu::Closed
        } else {
            PowerMenu::Open
        };
    }

    /// The user picked `action`. Returns the action to carry out now, if
    /// any; an action that needs confirmation asks first.
    pub fn choose(&mut self, action: PowerAction) -> Option<PowerAction> {
        match *self {
            PowerMenu::Open if action.needs_confirmation() => {
                *self = PowerMenu::Confirm(action);
                None
            }
            PowerMenu::Open => {
                *self = PowerMenu::Closed;
                Some(action)
            }
            PowerMenu::Confirm(asked) if asked == action => {
                *self = PowerMenu::Closed;
                Some(action)
            }
            PowerMenu::Confirm(_) | PowerMenu::Closed => None,
        }
    }

    pub fn cancel(&mut self) {
        *self = PowerMenu::Closed;
    }
}

/// Whether `LOSK_POWER_DRY_RUN` (given its value) asks to only log power
/// commands. Unset, empty, `0` and `false` mean no.
pub fn dry_run(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|v| {
        let v = v.to_string_lossy();
        let v = v.trim();
        !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_and_sleep_run_at_once() {
        for action in [PowerAction::Lock, PowerAction::Sleep] {
            let mut menu = PowerMenu::default();
            menu.toggle();
            assert_eq!(menu.choose(action), Some(action));
            assert_eq!(menu, PowerMenu::Closed);
        }
    }

    #[test]
    fn restart_and_shut_down_ask_first() {
        for action in [PowerAction::Restart, PowerAction::ShutDown] {
            let mut menu = PowerMenu::default();
            menu.toggle();
            assert_eq!(menu.choose(action), None);
            assert_eq!(menu, PowerMenu::Confirm(action));
            assert!(!action.question().is_empty());
            assert_eq!(menu.choose(action), Some(action));
            assert_eq!(menu, PowerMenu::Closed);
        }
    }

    #[test]
    fn cancel_and_toggle_close_without_acting() {
        let mut menu = PowerMenu::default();
        menu.toggle();
        assert_eq!(menu.choose(PowerAction::ShutDown), None);
        // Only the asked-about action confirms.
        assert_eq!(menu.choose(PowerAction::Restart), None);
        menu.cancel();
        assert_eq!(menu, PowerMenu::Closed);
        assert_eq!(menu.choose(PowerAction::Lock), None);
        menu.toggle();
        menu.toggle();
        assert!(!menu.is_open());
    }

    #[test]
    fn dry_run_needs_a_truthy_value() {
        use std::ffi::OsStr;
        assert!(!dry_run(None));
        for off in ["", "0", "false", "FALSE", " 0 "] {
            assert!(!dry_run(Some(OsStr::new(off))), "{off:?}");
        }
        for on in ["1", "yes", "true"] {
            assert!(dry_run(Some(OsStr::new(on))), "{on:?}");
        }
    }

    #[test]
    fn actions_map_to_logind_commands() {
        assert_eq!(
            PowerAction::Lock.command(),
            ("loginctl", &["lock-session"][..])
        );
        assert_eq!(
            PowerAction::Sleep.command(),
            ("systemctl", &["suspend"][..])
        );
        assert_eq!(
            PowerAction::Restart.command(),
            ("systemctl", &["reboot"][..])
        );
        assert_eq!(
            PowerAction::ShutDown.command(),
            ("systemctl", &["poweroff"][..])
        );
    }
}
