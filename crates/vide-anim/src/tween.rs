//! Duration-based interpolation with an easing curve.

use std::time::Duration;

use crate::animatable::Animatable;
use crate::easing::Easing;

/// Interpolates from one value to another over a duration.
///
/// ```
/// use std::time::Duration;
/// use vide_anim::{Easing, Tween};
///
/// let tween = Tween::new(0.0_f32, 1.0)
///     .duration(Duration::from_millis(100))
///     .easing(Easing::Linear)
///     .delay(Duration::from_millis(50));
/// assert_eq!(tween.sample(Duration::from_millis(25)), 0.0);
/// assert!((tween.sample(Duration::from_millis(100)) - 0.5).abs() < 0.001);
/// assert!(tween.finished(Duration::from_millis(150)));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Tween<T> {
    from: T,
    to: T,
    duration: Duration,
    delay: Duration,
    easing: Easing,
}

impl<T: Animatable> Tween<T> {
    /// A linear tween of 200 milliseconds.
    pub fn new(from: T, to: T) -> Self {
        Self {
            from,
            to,
            duration: Duration::from_millis(200),
            delay: Duration::ZERO,
            easing: Easing::Ease,
        }
    }

    /// Sets how long the interpolation lasts after the delay.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Waits before the interpolation starts.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Sets the easing curve.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Starting value.
    pub fn from(&self) -> &T {
        &self.from
    }

    /// Ending value.
    pub fn to(&self) -> &T {
        &self.to
    }

    /// Duration of the interpolation, excluding delay.
    pub fn duration_value(&self) -> Duration {
        self.duration
    }

    /// Total time until the tween finishes.
    pub fn total(&self) -> Duration {
        self.delay.saturating_add(self.duration)
    }

    /// Value at `elapsed` from the start of the delay.
    pub fn sample(&self, elapsed: Duration) -> T {
        if elapsed < self.delay {
            return self.from.clone();
        }
        if self.duration.is_zero() {
            return self.to.clone();
        }
        let t = (elapsed - self.delay).as_secs_f32() / self.duration.as_secs_f32();
        if t >= 1.0 {
            self.to.clone()
        } else {
            T::lerp(&self.from, &self.to, self.easing.sample(t))
        }
    }

    /// Returns `true` once the delay and duration have elapsed.
    pub fn finished(&self, elapsed: Duration) -> bool {
        elapsed >= self.total()
    }
}
