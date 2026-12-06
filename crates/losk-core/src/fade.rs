//! Fading the panel after inactivity, so it covers less of the screen while
//! the user is not using it.

use std::time::{Duration, Instant};

/// How often the opacity is updated while the panel is fading.
const FRAME: Duration = Duration::from_millis(16);

/// Settings for fading.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FadeConfig {
    pub enabled: bool,
    /// Inactivity before the panel starts fading.
    pub delay: Duration,
    /// Opacity of the faded panel (0–1).
    pub opacity: f32,
    /// How long the fade itself takes.
    pub transition: Duration,
}

impl Default for FadeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            delay: Duration::from_secs(10),
            opacity: 0.35,
            transition: Duration::from_millis(400),
        }
    }
}

/// Tracks activity and computes the panel's opacity.
#[derive(Clone, Debug)]
pub struct Fade {
    config: FadeConfig,
    last_activity: Instant,
}

impl Fade {
    pub fn new(config: FadeConfig, now: Instant) -> Self {
        Self {
            config,
            last_activity: now,
        }
    }

    pub fn config(&self) -> FadeConfig {
        self.config
    }

    pub fn set_config(&mut self, config: FadeConfig, now: Instant) {
        self.config = config;
        self.last_activity = now;
    }

    /// The user did something with the panel.
    pub fn activity(&mut self, now: Instant) {
        self.last_activity = now;
    }

    /// The panel opacity at `now`.
    pub fn opacity(&self, now: Instant) -> f32 {
        let Some(fading) = self.fading_for(now).filter(|_| self.fades()) else {
            return 1.;
        };
        let transition = self.config.transition.as_secs_f32();
        let t = if transition <= 0. {
            1.
        } else {
            (fading.as_secs_f32() / transition).min(1.)
        };
        let target = self.config.opacity.clamp(0., 1.);
        1. + (target - 1.) * t
    }

    /// How long until the opacity next changes, or `None` if it is settled.
    pub fn next_change(&self, now: Instant) -> Option<Duration> {
        if !self.fades() {
            return None;
        }
        let idle = now.saturating_duration_since(self.last_activity);
        if idle < self.config.delay {
            return Some(self.config.delay - idle);
        }
        let left = self
            .config
            .transition
            .checked_sub(idle - self.config.delay)
            .filter(|left| !left.is_zero())?;
        // About one frame at a time, landing exactly on the end.
        Some(left.min(FRAME))
    }

    /// Whether there is any fading to do. A target of full opacity (or NaN)
    /// never changes anything.
    fn fades(&self) -> bool {
        self.config.enabled && self.config.opacity < 1.
    }

    /// Time spent fading so far, if the fade has started.
    fn fading_for(&self, now: Instant) -> Option<Duration> {
        if !self.config.enabled {
            return None;
        }
        now.saturating_duration_since(self.last_activity)
            .checked_sub(self.config.delay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn fade(t0: Instant) -> Fade {
        Fade::new(
            FadeConfig {
                enabled: true,
                delay: 1000 * MS,
                opacity: 0.2,
                transition: 100 * MS,
            },
            t0,
        )
    }

    #[test]
    fn stays_opaque_until_the_delay() {
        let t0 = Instant::now();
        let f = fade(t0);
        assert_eq!(f.opacity(t0), 1.);
        assert_eq!(f.opacity(t0 + 999 * MS), 1.);
        assert_eq!(f.next_change(t0 + 400 * MS), Some(600 * MS));
    }

    #[test]
    fn fades_to_the_target_over_the_transition() {
        let t0 = Instant::now();
        let f = fade(t0);
        assert!((f.opacity(t0 + 1050 * MS) - 0.6).abs() < 1e-4);
        assert!((f.opacity(t0 + 1100 * MS) - 0.2).abs() < 1e-4);
        assert!((f.opacity(t0 + 9000 * MS) - 0.2).abs() < 1e-4);
        assert!(f.next_change(t0 + 1050 * MS).is_some());
        assert_eq!(f.next_change(t0 + 1100 * MS), None);
    }

    #[test]
    fn activity_restores_full_opacity() {
        let t0 = Instant::now();
        let mut f = fade(t0);
        f.activity(t0 + 5000 * MS);
        assert_eq!(f.opacity(t0 + 5000 * MS), 1.);
        assert_eq!(f.next_change(t0 + 5000 * MS), Some(1000 * MS));
    }

    #[test]
    fn last_frame_lands_on_the_end() {
        let t0 = Instant::now();
        let f = fade(t0);
        assert_eq!(f.next_change(t0 + 1000 * MS), Some(16 * MS));
        assert_eq!(f.next_change(t0 + 1090 * MS), Some(10 * MS));
    }

    #[test]
    fn instant_transition_settles_at_the_delay() {
        let t0 = Instant::now();
        let mut f = fade(t0);
        f.set_config(
            FadeConfig {
                transition: Duration::ZERO,
                ..f.config()
            },
            t0,
        );
        assert_eq!(f.next_change(t0 + 999 * MS), Some(MS));
        assert!((f.opacity(t0 + 1000 * MS) - 0.2).abs() < 1e-4);
        assert_eq!(f.next_change(t0 + 1000 * MS), None);
    }

    #[test]
    fn activity_mid_fade_starts_over() {
        let t0 = Instant::now();
        let mut f = fade(t0);
        assert!(f.opacity(t0 + 1050 * MS) < 1.);
        f.activity(t0 + 1050 * MS);
        assert_eq!(f.opacity(t0 + 1050 * MS), 1.);
        assert_eq!(f.next_change(t0 + 1050 * MS), Some(1000 * MS));
    }

    #[test]
    fn opacity_is_clamped() {
        let t0 = Instant::now();
        let mut f = fade(t0);
        f.set_config(
            FadeConfig {
                opacity: -1.,
                ..f.config()
            },
            t0,
        );
        assert_eq!(f.opacity(t0 + 5000 * MS), 0.);
        f.set_config(
            FadeConfig {
                opacity: 2.,
                ..f.config()
            },
            t0,
        );
        assert_eq!(f.opacity(t0 + 5000 * MS), 1.);
        // Nothing to animate when the target is fully opaque.
        assert_eq!(f.next_change(t0), None);
        f.set_config(
            FadeConfig {
                opacity: f32::NAN,
                ..f.config()
            },
            t0,
        );
        assert_eq!(f.opacity(t0 + 5000 * MS), 1.);
        assert_eq!(f.next_change(t0), None);
    }

    #[test]
    fn disabled_never_fades() {
        let t0 = Instant::now();
        let mut f = fade(t0);
        f.set_config(
            FadeConfig {
                enabled: false,
                ..f.config()
            },
            t0,
        );
        assert_eq!(f.opacity(t0 + 60_000 * MS), 1.);
        assert_eq!(f.next_change(t0), None);
    }
}
