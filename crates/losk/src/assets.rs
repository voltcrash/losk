//! Icons embedded in the binary.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};
use losk_core::{Modifier, SystemControl};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*
        ];
    };
}

icons!(
    "brightness-down",
    "brightness-up",
    "mission-control",
    "launchpad",
    "illumination-down",
    "illumination-up",
    "previous",
    "play-pause",
    "next",
    "mute",
    "volume-down",
    "volume-up",
    "power",
    "dwell",
    "shift",
    "caps-lock",
    "tab",
    "delete",
    "return",
    "command",
    "option",
    "control",
    "arrow-up",
    "arrow-down",
    "arrow-left",
    "arrow-right",
    "close",
    "more",
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, data)| Cow::Borrowed(*data)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::new_static(p))
            .collect())
    }
}

/// The icon drawn on a function-row key.
pub fn control_icon(control: SystemControl) -> &'static str {
    match control {
        SystemControl::BrightnessDown => "icons/brightness-down.svg",
        SystemControl::BrightnessUp => "icons/brightness-up.svg",
        SystemControl::MissionControl => "icons/mission-control.svg",
        SystemControl::Launchpad => "icons/launchpad.svg",
        SystemControl::IlluminationDown => "icons/illumination-down.svg",
        SystemControl::IlluminationUp => "icons/illumination-up.svg",
        SystemControl::Previous => "icons/previous.svg",
        SystemControl::PlayPause => "icons/play-pause.svg",
        SystemControl::Next => "icons/next.svg",
        SystemControl::Mute => "icons/mute.svg",
        SystemControl::VolumeDown => "icons/volume-down.svg",
        SystemControl::VolumeUp => "icons/volume-up.svg",
    }
}

/// The icon drawn on a modifier key, if it has one (`fn` is spelled out).
pub fn modifier_icon(modifier: Modifier) -> Option<&'static str> {
    Some(match modifier {
        Modifier::Shift => "icons/shift.svg",
        Modifier::Control => "icons/control.svg",
        Modifier::Option => "icons/option.svg",
        Modifier::Command => "icons/command.svg",
        Modifier::Fn => return None,
    })
}

/// The icon for a named key's label, if it is drawn as one.
pub fn label_icon(label: &str) -> Option<&'static str> {
    Some(match label {
        "tab" => "icons/tab.svg",
        "delete" => "icons/delete.svg",
        "return" => "icons/return.svg",
        "▲" => "icons/arrow-up.svg",
        "▼" => "icons/arrow-down.svg",
        "◀" => "icons/arrow-left.svg",
        "▶" => "icons/arrow-right.svg",
        _ => return None,
    })
}

pub const CAPS_LOCK_ICON: &str = "icons/caps-lock.svg";
pub const POWER_ICON: &str = "icons/power.svg";
pub const DWELL_ICON: &str = "icons/dwell.svg";
pub const CLOSE_ICON: &str = "icons/close.svg";
pub const MORE_ICON: &str = "icons/more.svg";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_icon_is_embedded() {
        use SystemControl::*;
        for control in [
            BrightnessDown,
            BrightnessUp,
            MissionControl,
            Launchpad,
            IlluminationDown,
            IlluminationUp,
            Previous,
            PlayPause,
            Next,
            Mute,
            VolumeDown,
            VolumeUp,
        ] {
            let path = control_icon(control);
            assert!(Assets.load(path).unwrap().is_some(), "missing {path}");
        }
        for modifier in Modifier::ALL {
            if let Some(path) = modifier_icon(modifier) {
                assert!(Assets.load(path).unwrap().is_some(), "missing {path}");
            }
        }
        for label in ["tab", "delete", "return", "▲", "▼", "◀", "▶"] {
            let path = label_icon(label).unwrap();
            assert!(Assets.load(path).unwrap().is_some(), "missing {path}");
        }
        assert!(Assets.load(CAPS_LOCK_ICON).unwrap().is_some());
        assert!(Assets.load(POWER_ICON).unwrap().is_some());
        assert!(Assets.load(DWELL_ICON).unwrap().is_some());
        assert!(Assets.load(CLOSE_ICON).unwrap().is_some());
        assert!(Assets.load(MORE_ICON).unwrap().is_some());
    }
}
