//! Dwell clicking: resting the pointer on a target for a while clicks it,
//! for people who can move a pointer but not press a button.

use std::time::{Duration, Instant};

/// Settings for dwell clicking.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DwellConfig {
    /// How long the pointer has to rest before a click.
    pub delay: Duration,
    /// How far (in logical pixels) the pointer may drift while resting.
    pub tolerance: f32,
}

impl Default for DwellConfig {
    fn default() -> Self {
        Self {
            delay: Duration::from_secs(1),
            tolerance: 6.,
        }
    }
}

/// Tracks where the pointer rests and decides when to click.
#[derive(Clone, Debug)]
pub struct Dwell<T> {
    config: DwellConfig,
    /// The target under the pointer, where the rest started and when.
    rest: Option<Rest<T>>,
    /// While set, nothing is dwelt on until the pointer moves away from
    /// this point.
    paused_at: Option<(f32, f32)>,
}

#[derive(Clone, Debug)]
struct Rest<T> {
    target: T,
    origin: (f32, f32),
    since: Instant,
    /// A rest clicks once; the pointer has to move to click again.
    fired: bool,
}

impl<T: Clone + PartialEq> Dwell<T> {
    pub fn new(config: DwellConfig) -> Self {
        Self {
            config,
            rest: None,
            paused_at: None,
        }
    }

    pub fn config(&self) -> DwellConfig {
        self.config
    }

    pub fn set_config(&mut self, config: DwellConfig) {
        self.config = config;
    }

    /// Reports the pointer position and the target under it.
    pub fn pointer_moved(&mut self, position: (f32, f32), target: Option<T>, now: Instant) {
        if let Some(origin) = self.paused_at {
            let (dx, dy) = (position.0 - origin.0, position.1 - origin.1);
            if dx.hypot(dy) <= self.config.tolerance {
                return;
            }
            self.paused_at = None;
        }
        let Some(target) = target else {
            self.rest = None;
            return;
        };
        if let Some(rest) = &self.rest {
            let (dx, dy) = (position.0 - rest.origin.0, position.1 - rest.origin.1);
            let drifted = dx.hypot(dy) > self.config.tolerance;
            if rest.target == target && !drifted {
                return;
            }
        }
        self.rest = Some(Rest {
            target,
            origin: position,
            since: now,
            fired: false,
        });
    }

    /// Records that the target under the pointer was just clicked by other
    /// means (a real click, or toggling dwell itself), so resting there does
    /// not click it again until the pointer moves away. This replaces any
    /// pause: the click is the newest thing that happened under the pointer.
    pub fn mark_clicked(&mut self, position: (f32, f32), target: Option<T>, now: Instant) {
        self.paused_at = None;
        self.rest = target.map(|target| Rest {
            target,
            origin: position,
            since: now,
            fired: true,
        });
    }

    /// What is under a still pointer just changed by itself (a menu opened
    /// or closed): click nothing until the pointer moves away, so a rest
    /// can't click something the user never pointed at.
    pub fn pause_at(&mut self, position: (f32, f32)) {
        self.rest = None;
        self.paused_at = Some(position);
    }

    /// The pointer left every target.
    pub fn pointer_left(&mut self) {
        self.rest = None;
        self.paused_at = None;
    }

    /// Returns the target to click once the pointer has rested long enough.
    pub fn tick(&mut self, now: Instant) -> Option<T> {
        let rest = self.rest.as_mut()?;
        if rest.fired || now.duration_since(rest.since) < self.config.delay {
            return None;
        }
        rest.fired = true;
        Some(rest.target.clone())
    }

    /// The target being dwelt on and how far along the click is (0–1).
    pub fn progress(&self, now: Instant) -> Option<(&T, f32)> {
        let rest = self.rest.as_ref().filter(|rest| !rest.fired)?;
        let elapsed = now.duration_since(rest.since).as_secs_f32();
        let delay = self.config.delay.as_secs_f32().max(f32::EPSILON);
        Some((&rest.target, (elapsed / delay).min(1.)))
    }

    /// Whether a click is pending, i.e. the caller should keep ticking.
    pub fn is_pending(&self) -> bool {
        self.rest.as_ref().is_some_and(|rest| !rest.fired)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn dwell() -> Dwell<&'static str> {
        Dwell::new(DwellConfig {
            delay: 1000 * MS,
            tolerance: 5.,
        })
    }

    #[test]
    fn clicks_once_after_the_delay() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pointer_moved((10., 10.), Some("a"), t0);
        assert_eq!(d.tick(t0 + 999 * MS), None);
        assert_eq!(d.tick(t0 + 1000 * MS), Some("a"));
        assert_eq!(d.tick(t0 + 5000 * MS), None);
        assert!(!d.is_pending());
    }

    #[test]
    fn marked_target_waits_for_the_pointer_to_move() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.mark_clicked((10., 10.), Some("a"), t0);
        assert!(!d.is_pending());
        d.pointer_moved((12., 10.), Some("a"), t0 + 100 * MS);
        assert_eq!(d.tick(t0 + 5000 * MS), None);
        // Moving away and back re-arms it.
        d.pointer_moved((30., 10.), Some("a"), t0 + 5100 * MS);
        assert_eq!(d.tick(t0 + 6100 * MS), Some("a"));
    }

    #[test]
    fn a_pause_holds_until_the_pointer_moves_away() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pointer_moved((10., 10.), Some("a"), t0);
        d.pause_at((10., 10.));
        assert!(!d.is_pending());
        // Something new appears under the still pointer.
        d.pointer_moved((12., 10.), Some("b"), t0 + 100 * MS);
        assert_eq!(d.tick(t0 + 5000 * MS), None);
        // Moving away resumes dwelling.
        d.pointer_moved((30., 10.), Some("b"), t0 + 5100 * MS);
        assert_eq!(d.tick(t0 + 6100 * MS), Some("b"));
    }

    #[test]
    fn a_click_replaces_an_earlier_pause() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pause_at((10., 10.));
        d.mark_clicked((50., 50.), Some("x"), t0);
        // Coming back to where the pause was dwells as usual.
        d.pointer_moved((10., 10.), Some("b"), t0 + 100 * MS);
        assert_eq!(d.tick(t0 + 1100 * MS), Some("b"));
    }

    #[test]
    fn small_drift_keeps_the_rest() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pointer_moved((10., 10.), Some("a"), t0);
        d.pointer_moved((13., 13.), Some("a"), t0 + 500 * MS);
        assert_eq!(d.tick(t0 + 1000 * MS), Some("a"));
    }

    #[test]
    fn moving_away_restarts_and_rearms() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pointer_moved((10., 10.), Some("a"), t0);
        assert_eq!(d.tick(t0 + 1000 * MS), Some("a"));
        // Moving more than the tolerance on the same key re-arms it.
        d.pointer_moved((30., 10.), Some("a"), t0 + 1100 * MS);
        assert_eq!(d.tick(t0 + 2000 * MS), None);
        assert_eq!(d.tick(t0 + 2100 * MS), Some("a"));
    }

    #[test]
    fn changing_target_restarts_the_timer() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pointer_moved((10., 10.), Some("a"), t0);
        d.pointer_moved((11., 10.), Some("b"), t0 + 800 * MS);
        assert_eq!(d.tick(t0 + 1000 * MS), None);
        assert_eq!(d.tick(t0 + 1800 * MS), Some("b"));
    }

    #[test]
    fn leaving_cancels() {
        let t0 = Instant::now();
        let mut d = dwell();
        d.pointer_moved((10., 10.), Some("a"), t0);
        d.pointer_left();
        assert_eq!(d.tick(t0 + 2000 * MS), None);
        d.pointer_moved((10., 10.), Some("a"), t0 + 2000 * MS);
        d.pointer_moved((10., 10.), None, t0 + 2100 * MS);
        assert_eq!(d.tick(t0 + 4000 * MS), None);
    }

    #[test]
    fn progress_rises_then_disappears_after_the_click() {
        let t0 = Instant::now();
        let mut d = dwell();
        assert!(d.progress(t0).is_none());
        d.pointer_moved((0., 0.), Some("a"), t0);
        let (target, p) = d.progress(t0 + 250 * MS).unwrap();
        assert_eq!(*target, "a");
        assert!((p - 0.25).abs() < 1e-3);
        assert_eq!(d.progress(t0 + 2000 * MS).unwrap().1, 1.);
        d.tick(t0 + 2000 * MS);
        assert!(d.progress(t0 + 2000 * MS).is_none());
    }
}
