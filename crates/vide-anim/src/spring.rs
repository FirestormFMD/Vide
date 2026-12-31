//! Interruptible springs that keep their velocity when retargeted.

use crate::animatable::{Animatable, MAX_CHANNELS};

/// Physical parameters of a spring.
///
/// Higher stiffness reaches the target sooner. Higher damping reduces
/// oscillation. Mass defaults to `1.0`.
///
/// ```
/// use vide_anim::Spring;
///
/// let spring = Spring::snappy();
/// assert!(spring.stiffness > Spring::gentle().stiffness);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Mass of the moving value. Values at or below zero become `1.0`.
    pub mass: f32,
    /// Restoring force. Values at or below zero become `1.0`.
    pub stiffness: f32,
    /// Resistance to motion. Negative values become `0.0`.
    pub damping: f32,
    /// Distance from the target at which the spring may rest.
    pub rest_distance: f32,
    /// Speed at which the spring may rest.
    pub rest_speed: f32,
}

impl Default for Spring {
    fn default() -> Self {
        Self::snappy()
    }
}

impl Spring {
    /// A lively spring suitable for buttons and toggles.
    pub const fn snappy() -> Self {
        Self {
            mass: 1.0,
            stiffness: 180.0,
            damping: 22.0,
            rest_distance: 0.01,
            rest_speed: 0.01,
        }
    }

    /// A slower spring for large movements.
    pub const fn gentle() -> Self {
        Self {
            mass: 1.0,
            stiffness: 80.0,
            damping: 16.0,
            rest_distance: 0.01,
            rest_speed: 0.01,
        }
    }

    /// Builds a spring from stiffness and damping, with mass `1.0`.
    pub const fn new(stiffness: f32, damping: f32) -> Self {
        Self {
            stiffness,
            damping,
            ..Self::snappy()
        }
    }

    fn sanitized(self) -> Self {
        Self {
            mass: if self.mass.is_finite() && self.mass > 0.0 {
                self.mass
            } else {
                1.0
            },
            stiffness: if self.stiffness.is_finite() && self.stiffness > 0.0 {
                self.stiffness
            } else {
                1.0
            },
            damping: if self.damping.is_finite() && self.damping > 0.0 {
                self.damping
            } else {
                0.0
            },
            rest_distance: self.rest_distance.max(0.0),
            rest_speed: self.rest_speed.max(0.0),
        }
    }
}

/// Live state of a spring moving toward a target.
///
/// Retargeting keeps the current velocity, so reversing a hover feels
/// continuous.
///
/// ```
/// use vide_anim::{Spring, SpringMotion};
///
/// let mut motion = SpringMotion::new(0.0_f32, 1.0);
/// motion.advance(Spring::snappy(), 0.05);
/// assert!(motion.value() > 0.0 && motion.value() < 1.0);
/// motion.retarget(0.0);
/// assert!(motion.velocity_channel(0).abs() > 0.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct SpringMotion<T> {
    value: T,
    target: T,
    velocity: [f32; MAX_CHANNELS],
}

impl<T: Animatable> SpringMotion<T> {
    /// Starts at `from` with zero velocity, aimed at `target`.
    pub fn new(from: T, target: T) -> Self {
        Self {
            value: from,
            target,
            velocity: [0.0; MAX_CHANNELS],
        }
    }

    /// Current value.
    pub fn value(&self) -> T {
        self.value.clone()
    }

    /// Current target.
    pub fn target(&self) -> T {
        self.target.clone()
    }

    /// Velocity of one channel, in units per second.
    pub fn velocity_channel(&self, index: usize) -> f32 {
        self.velocity.get(index).copied().unwrap_or(0.0)
    }

    /// Aims at a new target without changing value or velocity.
    pub fn retarget(&mut self, target: T) {
        self.target = target;
    }

    /// Jumps to `value` and clears velocity.
    pub fn snap(&mut self, value: T) {
        self.target = value.clone();
        self.value = value;
        self.velocity = [0.0; MAX_CHANNELS];
    }

    /// Integrates the spring by `dt` seconds. Returns `true` while still moving.
    pub fn advance(&mut self, spring: Spring, dt: f32) -> bool {
        let spring = spring.sanitized();
        let mut remaining = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if remaining == 0.0 {
            return !self.at_rest(spring);
        }
        // Integrate in small steps so a long test jump or a hitch stays stable.
        while remaining > 0.0 {
            let slice = remaining.min(0.05);
            remaining -= slice;
            if !self.integrate(spring, slice) {
                return false;
            }
        }
        true
    }

    fn integrate(&mut self, spring: Spring, dt: f32) -> bool {
        let mut value = [0.0; MAX_CHANNELS];
        let mut target = [0.0; MAX_CHANNELS];
        self.value.write_channels(&mut value);
        self.target.write_channels(&mut target);
        let n = self.value.channel_count().min(MAX_CHANNELS);
        let steps = ((dt / (1.0 / 240.0)).ceil() as u32).clamp(1, 16);
        let h = dt / steps as f32;
        for _ in 0..steps {
            for i in 0..n {
                let force =
                    -spring.stiffness * (value[i] - target[i]) - spring.damping * self.velocity[i];
                self.velocity[i] += (force / spring.mass) * h;
                value[i] += self.velocity[i] * h;
            }
        }
        self.value = T::from_channels(&value, &self.target);
        if self.at_rest(spring) {
            self.snap(self.target.clone());
            false
        } else {
            true
        }
    }

    fn at_rest(&self, spring: Spring) -> bool {
        let mut value = [0.0; MAX_CHANNELS];
        let mut target = [0.0; MAX_CHANNELS];
        self.value.write_channels(&mut value);
        self.target.write_channels(&mut target);
        let n = self.value.channel_count().min(MAX_CHANNELS);
        (0..n).all(|i| {
            (value[i] - target[i]).abs() <= spring.rest_distance
                && self.velocity[i].abs() <= spring.rest_speed
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retarget_keeps_velocity() {
        let mut motion = SpringMotion::new(0.0_f32, 1.0);
        motion.advance(Spring::snappy(), 0.04);
        let velocity = motion.velocity_channel(0);
        assert!(velocity > 0.0);
        motion.retarget(0.0);
        assert_eq!(motion.velocity_channel(0), velocity);
        motion.advance(Spring::snappy(), 0.016);
        assert!(motion.value() < 1.0);
    }

    #[test]
    fn settles_on_the_target() {
        let mut motion = SpringMotion::new(0.0_f32, 10.0);
        for _ in 0..240 {
            if !motion.advance(Spring::snappy(), 1.0 / 60.0) {
                break;
            }
        }
        assert!((motion.value() - 10.0).abs() < 0.02);
    }
}
