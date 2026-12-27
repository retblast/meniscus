//! Shared smooth-resize animation helper for windows and surfaces.
//!
//! Consumers animate displayed bounds toward incoming target bounds using the
//! shared motion duration (`tokens.motion.durations.small`) and ease-out curve
//! (`tokens.motion.ease_out`), matching the tab-strip scroll easing in
//! [`crate::theme::tab`]. While animating, hosts can scale the previous backing
//! frame and commit the underlying engine resize once [`SmoothResize::settled_size`]
//! returns `Some`.

use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Point, Size, px};
use meniscus_core::theme::motion::{CubicBezier, Motion};

/// Tracks an eased bounds transition for a window or embedded surface.
#[derive(Clone, Copy, Debug)]
pub struct SmoothResize {
    current: Bounds<Pixels>,
    from: Bounds<Pixels>,
    target: Bounds<Pixels>,
    started: Option<Instant>,
    duration: Duration,
    curve: CubicBezier,
}

impl Default for SmoothResize {
    fn default() -> Self {
        let motion = Motion::default();
        Self {
            current: Bounds::default(),
            from: Bounds::default(),
            target: Bounds::default(),
            started: None,
            duration: motion.durations.small,
            curve: motion.ease_out,
        }
    }
}

impl SmoothResize {
    /// Create a tracker starting at `initial` with an explicit duration and curve.
    pub fn new(initial: Bounds<Pixels>, duration: Duration, curve: CubicBezier) -> Self {
        Self {
            current: initial,
            from: initial,
            target: initial,
            started: None,
            duration,
            curve,
        }
    }

    /// Create a tracker using the shared motion duration and ease-out curve.
    pub fn from_motion(initial: Bounds<Pixels>, motion: &Motion) -> Self {
        Self::new(initial, motion.durations.small, motion.ease_out)
    }

    /// Override the transition duration.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Override the easing curve.
    pub fn with_curve(mut self, curve: CubicBezier) -> Self {
        self.curve = curve;
        self
    }

    /// Begin or retarget a resize toward `bounds`.
    ///
    /// Returns `true` when the target or animation state changed. When
    /// `reduced_motion` is `true`, the duration is zero, or the current bounds
    /// are empty (zero width and height), the tracker snaps immediately.
    /// Retargeting mid-animation starts from the current eased bounds rather
    /// than queueing or snapping back.
    pub fn resize_to(
        &mut self,
        bounds: Bounds<Pixels>,
        now: Instant,
        reduced_motion: bool,
    ) -> bool {
        if self.target == bounds {
            if reduced_motion && self.started.is_some() {
                self.snap(bounds);
                return true;
            }
            return false;
        }

        if self.started.is_some() {
            self.current = self.eval_at(now);
        }

        if reduced_motion || self.duration.is_zero() || is_empty_bounds(self.current) {
            self.snap(bounds);
            return true;
        }

        self.from = self.current;
        self.target = bounds;
        self.started = Some(now);
        true
    }

    /// Advance the animation to `now` and return the current eased bounds.
    pub fn tick(&mut self, now: Instant) -> Bounds<Pixels> {
        let Some(started) = self.started else {
            return self.current;
        };

        let elapsed = now.saturating_duration_since(started).as_secs_f32();
        let duration = self.duration.as_secs_f32().max(0.001);
        let progress = (elapsed / duration).clamp(0., 1.);

        if progress >= 1. {
            self.snap(self.target);
        } else {
            let eased = self.curve.ease(progress);
            self.current = lerp_bounds(self.from, self.target, eased);
        }

        self.current
    }

    /// Whether a resize transition is currently in flight.
    pub fn is_animating(&self) -> bool {
        self.started.is_some()
    }

    /// The most recently computed eased bounds.
    pub fn current(&self) -> Bounds<Pixels> {
        self.current
    }

    /// The target bounds the tracker is easing toward.
    pub fn target(&self) -> Bounds<Pixels> {
        self.target
    }

    /// Returns the target size once the resize has settled, or `None` while animating.
    pub fn settled_size(&self) -> Option<Size<Pixels>> {
        (!self.is_animating()).then_some(self.target.size)
    }

    fn snap(&mut self, bounds: Bounds<Pixels>) {
        self.current = bounds;
        self.from = bounds;
        self.target = bounds;
        self.started = None;
    }

    fn eval_at(&self, now: Instant) -> Bounds<Pixels> {
        let Some(started) = self.started else {
            return self.current;
        };
        let elapsed = now.saturating_duration_since(started).as_secs_f32();
        let duration = self.duration.as_secs_f32().max(0.001);
        let progress = (elapsed / duration).clamp(0., 1.);
        if progress >= 1. {
            self.target
        } else {
            lerp_bounds(self.from, self.target, self.curve.ease(progress))
        }
    }
}

fn is_empty_bounds(bounds: Bounds<Pixels>) -> bool {
    bounds.size.width <= px(0.) || bounds.size.height <= px(0.)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn lerp_bounds(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let origin = Point::new(
        px(lerp(from.origin.x.into(), to.origin.x.into(), t)),
        px(lerp(from.origin.y.into(), to.origin.y.into(), t)),
    );
    let size = Size::new(
        px(lerp(from.size.width.into(), to.size.width.into(), t)),
        px(lerp(from.size.height.into(), to.size.height.into(), t)),
    );
    Bounds::new(origin, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(Point::new(px(x), px(y)), Size::new(px(w), px(h)))
    }

    #[test]
    fn test_smooth_resize_ease_progression() {
        let motion = Motion::default();
        let duration = motion.durations.small;
        let t0 = Instant::now();
        let start = rect(0., 0., 100., 80.);
        let end = rect(20., 10., 300., 240.);

        let mut resize = SmoothResize::from_motion(start, &motion);
        assert!(!resize.is_animating());
        assert_eq!(resize.settled_size(), Some(start.size));

        assert!(resize.resize_to(end, t0, false));
        assert!(resize.is_animating());
        assert_eq!(resize.settled_size(), None);
        assert_eq!(resize.target(), end);

        let mid = resize.tick(t0 + duration / 2);
        let mid_w: f32 = mid.size.width.into();
        let mid_h: f32 = mid.size.height.into();
        // ease_out at u=0.5 is strictly ahead of linear midpoint (200, 160).
        assert!(mid_w > 200. && mid_w < 300., "mid_w={mid_w}");
        assert!(mid_h > 160. && mid_h < 240., "mid_h={mid_h}");
        assert!(resize.is_animating());

        let final_bounds = resize.tick(t0 + duration);
        assert_eq!(final_bounds, end);
        assert!(!resize.is_animating());
        assert_eq!(resize.settled_size(), Some(end.size));
    }

    #[test]
    fn test_smooth_resize_retarget_mid_flight() {
        let motion = Motion::default();
        let duration = motion.durations.small;
        let t0 = Instant::now();
        let start = rect(0., 0., 100., 100.);
        let first_target = rect(0., 0., 300., 100.);
        let second_target = rect(0., 0., 500., 100.);

        let mut resize = SmoothResize::from_motion(start, &motion);
        assert!(resize.resize_to(first_target, t0, false));

        let t1 = t0 + duration / 2;
        let mid = resize.tick(t1);
        let mid_w: f32 = mid.size.width.into();

        // Retargeting mid-flight starts from the current eased bounds.
        assert!(resize.resize_to(second_target, t1, false));
        assert_eq!(resize.target(), second_target);
        assert!(resize.is_animating());

        let immediately_after = resize.tick(t1);
        let after_w: f32 = immediately_after.size.width.into();
        assert!(
            (after_w - mid_w).abs() < 0.01,
            "expected continuity from {mid_w}, got {after_w}"
        );

        let settled = resize.tick(t1 + duration);
        assert_eq!(settled, second_target);
        assert!(!resize.is_animating());
    }

    #[test]
    fn test_smooth_resize_reduced_motion_snaps() {
        let t0 = Instant::now();
        let start = rect(0., 0., 100., 100.);
        let target = rect(10., 20., 400., 300.);

        let mut resize = SmoothResize::from_motion(start, &Motion::default());
        assert!(resize.resize_to(target, t0, true));
        assert!(!resize.is_animating());
        assert_eq!(resize.current(), target);
        assert_eq!(resize.target(), target);
        assert_eq!(resize.settled_size(), Some(target.size));

        // Also snaps an in-flight animation when reduced_motion turns on.
        let next = rect(0., 0., 500., 500.);
        assert!(resize.resize_to(next, t0, false));
        assert!(resize.is_animating());
        assert!(resize.resize_to(next, t0 + Duration::from_millis(16), true));
        assert!(!resize.is_animating());
        assert_eq!(resize.current(), next);
    }

    #[test]
    fn test_smooth_resize_idle_and_zero_initial_bounds() {
        let t0 = Instant::now();
        let first = rect(0., 0., 800., 600.);

        let mut resize = SmoothResize::default();
        assert!(!resize.is_animating());
        assert_eq!(resize.current(), rect(0., 0., 0., 0.));

        // First resize from empty bounds snaps instead of animating from zero.
        assert!(resize.resize_to(first, t0, false));
        assert!(!resize.is_animating());
        assert_eq!(resize.current(), first);

        // Repeating the same target is a no-op.
        assert!(!resize.resize_to(first, t0 + Duration::from_millis(16), false));
        assert!(!resize.is_animating());
        assert_eq!(resize.tick(t0 + Duration::from_secs(1)), first);
    }
}
