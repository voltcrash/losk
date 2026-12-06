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

#[cfg(test)]
mod tests {
    use super::*;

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
