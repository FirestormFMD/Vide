//! Easing curves that map linear time onto animation progress.

/// How an animation progresses from start to end.
///
/// Named curves match the CSS easings of the same name. A cubic Bézier uses
/// the same control points as CSS `cubic-bezier()`.
///
/// ```
/// use vide_anim::Easing;
///
/// assert_eq!(Easing::Linear.sample(0.0), 0.0);
/// assert_eq!(Easing::Linear.sample(1.0), 1.0);
/// assert!(Easing::EaseOut.sample(0.5) > 0.5);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Easing {
    /// Constant speed.
    Linear,
    /// Slow start, matching CSS `ease-in`.
    EaseIn,
    /// Slow end, matching CSS `ease-out`.
    EaseOut,
    /// Slow start and end, matching CSS `ease-in-out`.
    EaseInOut,
    /// Slow start and end, matching CSS `ease`.
    #[default]
    Ease,
    /// Cubic Bézier with control points `(x1, y1)` and `(x2, y2)`.
    ///
    /// `x1` and `x2` are clamped to `0.0..=1.0`. `y` may leave that range
    /// for overshoot.
    CubicBezier {
        /// First control point x.
        x1: f32,
        /// First control point y.
        y1: f32,
        /// Second control point x.
        x2: f32,
        /// Second control point y.
        y2: f32,
    },
}

impl Easing {
    /// Standard CSS `ease`.
    pub const EASE: Self = Self::CubicBezier {
        x1: 0.25,
        y1: 0.1,
        x2: 0.25,
        y2: 1.0,
    };

    /// Maps `t` in `0.0..=1.0` through this curve.
    ///
    /// Values outside the range are clamped. NaN becomes `0.0`.
    pub fn sample(self, t: f32) -> f32 {
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        match self.canonical() {
            Self::Linear => t,
            Self::EaseIn => cubic_bezier(0.42, 0.0, 1.0, 1.0, t),
            Self::EaseOut => cubic_bezier(0.0, 0.0, 0.58, 1.0, t),
            Self::EaseInOut => cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Self::Ease => cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Self::CubicBezier { x1, y1, x2, y2 } => {
                cubic_bezier(x1.clamp(0.0, 1.0), y1, x2.clamp(0.0, 1.0), y2, t)
            }
        }
    }

    fn canonical(self) -> Self {
        match self {
            Self::Ease => Self::EASE,
            other => other,
        }
    }
}

/// Evaluates a unit cubic Bézier at progress `x`.
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let t = solve_t(x1, x2, x);
    bezier(y1, y2, t)
}

fn bezier(p1: f32, p2: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
}

fn bezier_deriv(p1: f32, p2: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    3.0 * u * u * p1 + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
}

fn solve_t(x1: f32, x2: f32, x: f32) -> f32 {
    let mut t = x;
    for _ in 0..8 {
        let current = bezier(x1, x2, t) - x;
        let deriv = bezier_deriv(x1, x2, t);
        if deriv.abs() < 1e-6 {
            break;
        }
        t = (t - current / deriv).clamp(0.0, 1.0);
        if current.abs() < 1e-6 {
            return t;
        }
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    t = x;
    for _ in 0..12 {
        let current = bezier(x1, x2, t);
        if (current - x).abs() < 1e-6 {
            return t;
        }
        if current < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) * 0.5;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_are_exact() {
        for easing in [
            Easing::Linear,
            Easing::EaseIn,
            Easing::EaseOut,
            Easing::EaseInOut,
            Easing::Ease,
            Easing::CubicBezier {
                x1: 0.2,
                y1: 0.0,
                x2: 0.0,
                y2: 1.0,
            },
        ] {
            assert_eq!(easing.sample(0.0), 0.0, "{easing:?}");
            assert_eq!(easing.sample(1.0), 1.0, "{easing:?}");
            assert_eq!(easing.sample(f32::NAN), 0.0);
        }
    }

    #[test]
    fn ease_out_is_ahead_of_linear() {
        assert!(Easing::EaseOut.sample(0.3) > 0.3);
        assert!(Easing::EaseIn.sample(0.3) < 0.3);
    }
}
