//! Popover open and retract motion state and easing helpers.
//!
//! Open motion progresses linearly from the current value to `1.0` so the
//! emerge blob shape controls the visual curve. Retract motion eases through
//! `cubic-bezier(0.65, 0.0, 0.35, 1.0)`.

use std::time::{Duration, Instant};

use meniscus_core::theme::Motion;

use super::Tokens;

/// Evaluate a CSS `cubic-bezier(x1, y1, x2, y2)` curve at normalized time `x`.
///
/// The input `x` is clamped to `[0.0, 1.0]`. Newton-Raphson iterations solve
/// for the curve parameter `t` where `B_x(t) == x`, with a bisection fallback
/// when the derivative is near zero.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }

    let sample_x = |t: f32| {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * x1 + 3.0 * inv * t * t * x2 + t * t * t
    };
    let sample_dx = |t: f32| {
        let inv = 1.0 - t;
        3.0 * inv * inv * x1 + 6.0 * inv * t * (x2 - x1) + 3.0 * t * t * (1.0 - x2)
    };
    let sample_y = |t: f32| {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * y1 + 3.0 * inv * t * t * y2 + t * t * t
    };

    let mut t = x;
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..8 {
        let err = sample_x(t) - x;
        if err.abs() < 1e-5 {
            return sample_y(t);
        }
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let dx = sample_dx(t);
        if dx.abs() < 1e-6 {
            t = 0.5 * (lo + hi);
        } else {
            let next = t - err / dx;
            t = if next > lo && next < hi {
                next
            } else {
                0.5 * (lo + hi)
            };
        }
    }
    sample_y(t)
}

/// Apply the popover retract easing curve `cubic-bezier(0.65, 0.0, 0.35, 1.0)`.
pub fn retract_ease(u: f32) -> f32 {
    cubic_bezier(0.65, 0.0, 0.35, 1.0, u.clamp(0.0, 1.0))
}

/// Stateful open/retract progress tracker for a popover or floating panel.
///
/// The default state is closed and idle at `0.0`.
#[derive(Clone, Copy, Debug)]
pub struct PopoverMotion {
    from: f32,
    target: f32,
    started: Option<Instant>,
    duration: Duration,
    open_duration: Duration,
    close_duration: Duration,
}

impl Default for PopoverMotion {
    fn default() -> Self {
        let defaults = Motion::default().popover;
        Self::with_durations(defaults.open, defaults.close)
    }
}

impl PopoverMotion {
    /// Create a closed popover motion state using the default motion tokens.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a closed popover motion state with explicit open and close durations.
    pub fn with_durations(open: Duration, close: Duration) -> Self {
        Self {
            from: 0.0,
            target: 0.0,
            started: None,
            duration: Duration::ZERO,
            open_duration: open,
            close_duration: close,
        }
    }

    /// Create a closed popover motion state from resolved theme tokens.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        Self::with_durations(tokens.motion.popover.open, tokens.motion.popover.close)
    }

    /// Return the current progress in `[0.0, 1.0]` at `now`.
    ///
    /// Returns `target` immediately under `reduced_motion` or when no animation
    /// is active. Opening uses linear progress; closing uses [`retract_ease`].
    pub fn progress(&self, now: Instant, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return self.target;
        }
        let Some(started) = self.started else {
            return self.target;
        };
        let duration_secs = self.duration.as_secs_f32();
        if duration_secs <= 0.0 {
            return self.target;
        }
        let elapsed = now.saturating_duration_since(started).as_secs_f32();
        let u = (elapsed / duration_secs).clamp(0.0, 1.0);
        let eased = if self.target < self.from {
            retract_ease(u)
        } else {
            u
        };
        (self.from + (self.target - self.from) * eased).clamp(0.0, 1.0)
    }

    /// Return `true` while retracting toward `0.0` with non-zero remaining progress.
    pub fn closing(&self, now: Instant, reduced_motion: bool) -> bool {
        self.started.is_some() && self.target == 0.0 && self.progress(now, reduced_motion) > 0.0
    }

    /// Return `true` while the motion has not yet reached its target at `now`.
    pub fn is_animating(&self, now: Instant, reduced_motion: bool) -> bool {
        if reduced_motion {
            return false;
        }
        if self.started.is_none() {
            return false;
        }
        (self.progress(now, reduced_motion) - self.target).abs() > f32::EPSILON
    }

    /// Return the target progress (`0.0` for closed, `1.0` for open).
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Start or reverse an animation toward `target` at the given `now`.
    ///
    /// Mid-flight reversals begin from the current progress and scale the
    /// remaining duration proportionally with a 1 ms floor. Snaps immediately
    /// under `reduced_motion` or when already at `target`.
    pub fn animate_to_at(&mut self, target: f32, now: Instant, reduced_motion: bool) {
        let target = target.clamp(0.0, 1.0);
        let current = self.progress(now, reduced_motion);
        if reduced_motion || (current - target).abs() <= f32::EPSILON {
            self.from = target;
            self.target = target;
            self.started = None;
            self.duration = Duration::ZERO;
            return;
        }

        let base = if target > current {
            self.open_duration
        } else {
            self.close_duration
        };
        let distance = (target - current).abs();
        let scaled = base.mul_f32(distance);
        let duration = scaled.max(Duration::from_millis(1));

        self.from = current;
        self.target = target;
        self.started = Some(now);
        self.duration = duration;
    }

    /// Start or reverse an animation toward `target` using `Instant::now()`.
    pub fn animate_to(&mut self, target: f32, reduced_motion: bool) {
        self.animate_to_at(target, Instant::now(), reduced_motion);
    }

    /// Animate toward the open state (`1.0`).
    pub fn emerge(&mut self, reduced_motion: bool) {
        self.animate_to(1.0, reduced_motion);
    }

    /// Animate toward the closed state (`0.0`).
    pub fn retract(&mut self, reduced_motion: bool) {
        self.animate_to(0.0, reduced_motion);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_popover_motion_cubic_bezier_endpoints() {
        assert_eq!(cubic_bezier(0.65, 0.0, 0.35, 1.0, -0.5), 0.0);
        assert_eq!(cubic_bezier(0.65, 0.0, 0.35, 1.0, 0.0), 0.0);
        assert_eq!(cubic_bezier(0.65, 0.0, 0.35, 1.0, 1.0), 1.0);
        assert_eq!(cubic_bezier(0.65, 0.0, 0.35, 1.0, 1.5), 1.0);
    }

    #[test]
    fn test_popover_motion_retract_ease_monotonic() {
        let mut prev = 0.0_f32;
        for step in 0..=20 {
            let u = step as f32 / 20.0;
            let value = retract_ease(u);
            assert!(
                value >= prev,
                "expected monotonic curve at u={u}: {value} < {prev}"
            );
            prev = value;
        }
        let mid = retract_ease(0.5);
        assert!(
            (mid - 0.5).abs() < 1e-2,
            "expected symmetric midpoint: {mid}"
        );
    }

    #[test]
    fn test_popover_motion_open_and_retract_timing() {
        let start = Instant::now();
        let mut motion =
            PopoverMotion::with_durations(Duration::from_millis(200), Duration::from_millis(100));
        assert_eq!(motion.target(), 0.0);
        assert_eq!(motion.progress(start, false), 0.0);
        assert!(!motion.closing(start, false));
        assert!(!motion.is_animating(start, false));

        motion.animate_to_at(1.0, start, false);
        assert_eq!(motion.target(), 1.0);
        assert!(motion.is_animating(start, false));
        assert!(!motion.closing(start, false));

        let mid_open = start + Duration::from_millis(100);
        assert!((motion.progress(mid_open, false) - 0.5).abs() < 1e-3);

        let end_open = start + Duration::from_millis(200);
        assert!((motion.progress(end_open, false) - 1.0).abs() < 1e-5);
        assert!(!motion.is_animating(end_open, false));

        motion.animate_to_at(0.0, end_open, false);
        assert_eq!(motion.target(), 0.0);
        assert!(motion.closing(end_open, false));
        assert!(motion.is_animating(end_open, false));

        let mid_close = end_open + Duration::from_millis(50);
        let p_close = motion.progress(mid_close, false);
        assert!(p_close > 0.0 && p_close < 1.0);
        assert!(motion.closing(mid_close, false));

        let end_close = end_open + Duration::from_millis(100);
        assert_eq!(motion.progress(end_close, false), 0.0);
        assert!(!motion.closing(end_close, false));
        assert!(!motion.is_animating(end_close, false));
    }

    #[test]
    fn test_popover_motion_mid_flight_reversal() {
        let start = Instant::now();
        let mut motion =
            PopoverMotion::with_durations(Duration::from_millis(200), Duration::from_millis(100));
        motion.animate_to_at(1.0, start, false);

        let mid = start + Duration::from_millis(100);
        let current = motion.progress(mid, false);
        assert!((current - 0.5).abs() < 1e-3);

        motion.animate_to_at(0.0, mid, false);
        assert!(motion.closing(mid, false));
        assert!((motion.progress(mid, false) - current).abs() < 1e-4);

        let done = mid + Duration::from_millis(50);
        assert_eq!(motion.progress(done, false), 0.0);
        assert!(!motion.closing(done, false));
    }

    #[test]
    fn test_popover_motion_reduced_motion_snaps() {
        let start = Instant::now();
        let mut motion =
            PopoverMotion::with_durations(Duration::from_millis(200), Duration::from_millis(100));
        motion.animate_to_at(1.0, start, true);
        assert_eq!(motion.progress(start, false), 1.0);
        assert!(!motion.is_animating(start, false));
        assert!(!motion.closing(start, false));

        motion.animate_to_at(0.0, start, false);
        assert_eq!(motion.progress(start, true), 0.0);
        assert!(!motion.is_animating(start, true));
        assert!(!motion.closing(start, true));
    }
}
