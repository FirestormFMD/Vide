use std::fmt;

use vide_scene::PhysicalSize;

use crate::Image;

/// How much two images may differ and still match.
///
/// The default allows each channel to be off by 2 and up to 0.1% of pixels
/// to exceed that, which absorbs rounding differences between GPUs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// Largest per-channel difference that still counts as equal.
    pub channel: u8,
    /// Fraction of pixels, in `0.0..=1.0`, allowed to exceed `channel`.
    pub max_differing_fraction: f64,
}

impl Tolerance {
    /// Requires identical pixels.
    pub const EXACT: Self = Self {
        channel: 0,
        max_differing_fraction: 0.0,
    };
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            channel: 2,
            max_differing_fraction: 0.001,
        }
    }
}

/// The outcome of [`compare`].
#[derive(Clone, Debug)]
pub enum Comparison {
    /// The images have different sizes.
    SizeMismatch {
        /// Size of the actual image.
        actual: PhysicalSize,
        /// Size of the expected image.
        expected: PhysicalSize,
    },
    /// The images were compared pixel by pixel.
    Pixels {
        /// Number of pixels outside the channel tolerance.
        differing: u64,
        /// Total number of pixels.
        total: u64,
        /// Largest difference seen in any channel.
        max_delta: u8,
        /// Whether the result is within tolerance.
        matched: bool,
        /// Differing pixels in magenta over a dimmed copy of the expected
        /// image. Present only on a mismatch.
        diff: Option<Image>,
    },
}

impl Comparison {
    /// Returns `true` if the images match within tolerance.
    pub fn matches(&self) -> bool {
        matches!(self, Self::Pixels { matched: true, .. })
    }

    /// Returns the diff image for a pixel mismatch.
    pub fn diff(&self) -> Option<&Image> {
        match self {
            Self::Pixels { diff, .. } => diff.as_ref(),
            Self::SizeMismatch { .. } => None,
        }
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SizeMismatch { actual, expected } => write!(
                f,
                "size is {}x{}, expected {}x{}",
                actual.width, actual.height, expected.width, expected.height
            ),
            Self::Pixels {
                differing,
                total,
                max_delta,
                ..
            } => write!(
                f,
                "{differing} of {total} pixels differ (largest channel difference {max_delta})"
            ),
        }
    }
}

/// Compares two images within `tolerance`.
///
/// ```
/// use vide_scene::PhysicalSize;
/// use vide_test::{Image, Tolerance, compare};
///
/// let size = PhysicalSize::new(1, 1);
/// let a = Image::from_rgba(size, vec![100, 100, 100, 255]).unwrap();
/// let b = Image::from_rgba(size, vec![101, 100, 100, 255]).unwrap();
/// assert!(compare(&a, &b, Tolerance::default()).matches());
/// assert!(!compare(&a, &b, Tolerance::EXACT).matches());
/// ```
pub fn compare(actual: &Image, expected: &Image, tolerance: Tolerance) -> Comparison {
    if actual.size() != expected.size() {
        return Comparison::SizeMismatch {
            actual: actual.size(),
            expected: expected.size(),
        };
    }
    let pairs = || {
        actual
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.pixels().as_chunks::<4>().0.iter())
    };
    let delta = |a: &[u8], b: &[u8]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0)
    };

    let mut differing = 0u64;
    let mut max_delta = 0u8;
    for (a, b) in pairs() {
        let d = delta(a, b);
        max_delta = max_delta.max(d);
        differing += u64::from(d > tolerance.channel);
    }
    let total = actual.size().area();
    let matched = differing as f64 <= tolerance.max_differing_fraction * total as f64;
    let diff = (!matched)
        .then(|| {
            let pixels = pairs()
                .flat_map(|(a, b)| {
                    if delta(a, b) > tolerance.channel {
                        [255, 0, 255, 255]
                    } else {
                        [b[0] / 4, b[1] / 4, b[2] / 4, 255]
                    }
                })
                .collect();
            Image::from_rgba(actual.size(), pixels).ok()
        })
        .flatten();
    Comparison::Pixels {
        differing,
        total,
        max_delta,
        matched,
        diff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(n: u32, v: u8) -> Image {
        Image::from_rgba(PhysicalSize::new(n, 1), [v, v, v, 255].repeat(n as usize)).unwrap()
    }

    #[test]
    fn size_mismatch_fails() {
        let c = compare(&gray(1, 0), &gray(2, 0), Tolerance::default());
        assert!(!c.matches());
        assert!(c.diff().is_none());
    }

    #[test]
    fn fraction_is_respected() {
        let expected = gray(10, 0);
        let mut bytes = expected.pixels().to_vec();
        bytes[0] = 50;
        let actual = Image::from_rgba(expected.size(), bytes).unwrap();
        let allow = |f| Tolerance {
            channel: 0,
            max_differing_fraction: f,
        };
        assert!(compare(&actual, &expected, allow(0.1)).matches());
        let c = compare(&actual, &expected, allow(0.05));
        assert!(!c.matches());
        assert_eq!(c.diff().unwrap().pixel(0, 0), Some([255, 0, 255, 255]));
    }
}
