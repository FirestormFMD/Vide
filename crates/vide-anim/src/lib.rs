//! Easing curves, tweens, springs and timelines.
//!
//! This crate holds the animation math. It knows nothing about widgets,
//! windows or GPUs, so tests can advance a fake clock and inspect the
//! values. `vide-core` drives these types from the UI clock.
//!
//! ```
//! use std::time::Duration;
//! use vide_anim::{Easing, Tween};
//!
//! let tween = Tween::new(0.0_f32, 10.0)
//!     .duration(Duration::from_millis(200))
//!     .easing(Easing::Linear);
//! assert_eq!(tween.sample(Duration::ZERO), 0.0);
//! assert!((tween.sample(Duration::from_millis(100)) - 5.0).abs() < 0.001);
//! assert_eq!(tween.sample(Duration::from_millis(200)), 10.0);
//! ```

#![forbid(unsafe_code)]

mod animatable;
mod easing;
mod spring;
mod timeline;
mod tween;

pub use animatable::{Animatable, Transform};
pub use easing::Easing;
pub use spring::{Spring, SpringMotion};
pub use timeline::{Repeat, Timeline, TimelineMode, TimelineSample};
pub use tween::Tween;

/// Longest step a spring integrates in one go, to stay stable after a hitch.
pub const MAX_STEP: std::time::Duration = std::time::Duration::from_millis(50);
