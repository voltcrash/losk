//! User settings, saved as TOML in `$XDG_CONFIG_HOME/losk/config.toml`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use losk_core::{DwellConfig, FadeConfig};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Show typing suggestions above the keys.
    pub suggestions: bool,
    pub dwell: DwellSettings,
    pub fade: FadeSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DwellSettings {
    /// How long the pointer rests before a dwell click, in milliseconds.
    pub delay_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FadeSettings {
    pub enabled: bool,
    /// Idle seconds before the keyboard fades.
    pub delay_secs: u64,
    /// Opacity of the faded keyboard, in percent.
    pub opacity_percent: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            suggestions: true,
            dwell: DwellSettings::default(),
            fade: FadeSettings::default(),
        }
    }
}

impl Default for DwellSettings {
    fn default() -> Self {
        Self {
            delay_ms: DwellConfig::default().delay.as_millis() as u64,
        }
    }
}

impl Default for FadeSettings {
    fn default() -> Self {
        let fade = FadeConfig::default();
        Self {
            enabled: fade.enabled,
            delay_secs: fade.delay.as_secs(),
            opacity_percent: (fade.opacity * 100.).round() as u8,
        }
    }
}

impl Settings {
    pub fn dwell_config(&self) -> DwellConfig {
        DwellConfig {
            delay: Duration::from_millis(self.dwell.delay_ms.clamp(100, 10_000)),
            ..DwellConfig::default()
        }
    }

    pub fn fade_config(&self) -> FadeConfig {
        FadeConfig {
            enabled: self.fade.enabled,
            delay: Duration::from_secs(self.fade.delay_secs.clamp(1, 3_600)),
            opacity: f32::from(self.fade.opacity_percent.clamp(5, 100)) / 100.,
            ..FadeConfig::default()
        }
    }

    /// The config file, or `None` without a home directory.
    pub fn path() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("losk").join("config.toml"))
    }

    /// Loads settings from `path`. A missing file gives the defaults; an
    /// unreadable one is reported and also gives the defaults, so a typo
    /// never keeps the keyboard from starting.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|err| {
                log::warn!("ignoring {}: {err}", path.display());
                Self::default()
            }),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => {
                log::warn!("could not read {}: {err}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        // A bare file name has an empty parent: the current directory.
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        // Write a sibling file and rename it so a crash never leaves a
        // half-written config.
        let tmp = path.with_extension("toml.tmp");
        let written = std::fs::write(&tmp, toml::to_string_pretty(self)?)
            .and_then(|()| std::fs::rename(&tmp, path));
        if written.is_err() {
            // Don't leave the sibling behind; the original error matters.
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(written?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Settings::load(&dir.path().join("config.toml")),
            Settings::default()
        );
    }

    #[test]
    fn round_trips_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("losk").join("config.toml");
        let settings = Settings {
            suggestions: false,
            dwell: DwellSettings { delay_ms: 1500 },
            fade: FadeSettings {
                opacity_percent: 50,
                ..FadeSettings::default()
            },
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
    }

    #[test]
    fn a_failed_save_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        // A directory where the config file should be can't be replaced.
        let path = dir.path().join("config.toml");
        std::fs::create_dir(&path).unwrap();
        assert!(Settings::default().save(&path).is_err());
        assert!(!dir.path().join("config.toml.tmp").exists());
    }

    #[test]
    fn partial_and_broken_files_fall_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[fade]\nenabled = false\n").unwrap();
        let settings = Settings::load(&path);
        assert!(!settings.fade.enabled);
        assert!(settings.suggestions);
        assert_eq!(settings.dwell, DwellSettings::default());

        std::fs::write(&path, "suggestions = \"maybe\"").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn configs_clamp_out_of_range_values() {
        let settings = Settings {
            dwell: DwellSettings { delay_ms: 0 },
            fade: FadeSettings {
                opacity_percent: 0,
                ..FadeSettings::default()
            },
            ..Settings::default()
        };
        assert_eq!(settings.dwell_config().delay, Duration::from_millis(100));
        assert!(settings.fade_config().opacity > 0.);

        // Huge hand-edited values would overflow `Instant` arithmetic.
        let settings = Settings {
            dwell: DwellSettings { delay_ms: u64::MAX },
            fade: FadeSettings {
                delay_secs: u64::MAX,
                opacity_percent: 255,
                ..FadeSettings::default()
            },
            ..Settings::default()
        };
        assert_eq!(settings.dwell_config().delay, Duration::from_secs(10));
        assert_eq!(settings.fade_config().delay, Duration::from_secs(3_600));
        assert_eq!(settings.fade_config().opacity, 1.);
    }
}
