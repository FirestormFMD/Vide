//! Values that animations can interpolate.

use vide_scene::{Color, Corners, Point, Size};

/// Maximum number of scalar channels an [`Animatable`] value uses.
pub const MAX_CHANNELS: usize = 8;

/// A value that can move smoothly from one state to another.
///
/// Colors interpolate in Oklab so a fade between two hues stays even.
/// Springs keep a velocity on each channel, which lets an interrupted
/// animation reverse without a jump.
pub trait Animatable: Clone + PartialEq + 'static {
    /// Number of scalar channels, at most 8.
    fn channel_count(&self) -> usize;

    /// Writes the channels into `out`. Unused slots stay unchanged.
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]);

    /// Rebuilds a value from channels written by [`write_channels`](Self::write_channels).
    fn from_channels(channels: &[f32; MAX_CHANNELS], like: &Self) -> Self;

    /// Linear interpolation. `t` is usually already eased.
    fn lerp(from: &Self, to: &Self, t: f32) -> Self {
        let t = if t.is_nan() { 0.0 } else { t };
        let mut a = [0.0; MAX_CHANNELS];
        let mut b = [0.0; MAX_CHANNELS];
        from.write_channels(&mut a);
        to.write_channels(&mut b);
        let mut out = [0.0; MAX_CHANNELS];
        let n = from.channel_count().min(MAX_CHANNELS);
        for i in 0..n {
            out[i] = a[i] + (b[i] - a[i]) * t;
        }
        Self::from_channels(&out, to)
    }
}

fn write_f32(value: f32, out: &mut [f32; MAX_CHANNELS]) {
    out[0] = value;
}

impl Animatable for f32 {
    fn channel_count(&self) -> usize {
        1
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        write_f32(*self, out);
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        channels[0]
    }
}

impl Animatable for f64 {
    fn channel_count(&self) -> usize {
        1
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        write_f32(*self as f32, out);
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        f64::from(channels[0])
    }
}

impl Animatable for Point {
    fn channel_count(&self) -> usize {
        2
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        out[0] = self.x;
        out[1] = self.y;
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        Self::new(channels[0], channels[1])
    }
}

impl Animatable for Size {
    fn channel_count(&self) -> usize {
        2
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        out[0] = self.width;
        out[1] = self.height;
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        Self::new(channels[0], channels[1])
    }
}

impl Animatable for Color {
    fn channel_count(&self) -> usize {
        4
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        let [l, a, b, alpha] = self.to_oklab();
        out[0] = l;
        out[1] = a;
        out[2] = b;
        out[3] = alpha;
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        Color::from_oklab(channels[0], channels[1], channels[2], channels[3])
    }
    fn lerp(from: &Self, to: &Self, t: f32) -> Self {
        from.mix_oklab(*to, t)
    }
}

impl Animatable for Corners {
    fn channel_count(&self) -> usize {
        4
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        out[0] = self.top_left;
        out[1] = self.top_right;
        out[2] = self.bottom_right;
        out[3] = self.bottom_left;
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        Self::new(channels[0], channels[1], channels[2], channels[3])
    }
}

/// A 2D transform: translation, scale and rotation around a widget's center.
///
/// Rotation is in degrees, clockwise-positive in Vide's y-down coordinates
/// matching the rest of the interface.
///
/// ```
/// use vide_anim::{Animatable, Transform};
/// use vide_scene::Point;
///
/// let mid = Transform::lerp(&Transform::IDENTITY, &Transform::translate(10.0, 0.0), 0.5);
/// assert_eq!(mid.translate, Point::new(5.0, 0.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Translation in logical pixels.
    pub translate: Point,
    /// Horizontal scale. `1.0` is unchanged.
    pub scale_x: f32,
    /// Vertical scale. `1.0` is unchanged.
    pub scale_y: f32,
    /// Rotation in degrees.
    pub rotation: f32,
}

impl Transform {
    /// No translation, unit scale and no rotation.
    pub const IDENTITY: Self = Self {
        translate: Point::ZERO,
        scale_x: 1.0,
        scale_y: 1.0,
        rotation: 0.0,
    };

    /// Translation only.
    pub const fn translate(x: f32, y: f32) -> Self {
        Self {
            translate: Point::new(x, y),
            ..Self::IDENTITY
        }
    }

    /// Uniform scale around the origin of the transform.
    pub const fn scale(factor: f32) -> Self {
        Self {
            scale_x: factor,
            scale_y: factor,
            ..Self::IDENTITY
        }
    }

    /// Rotation in degrees.
    pub const fn rotate(degrees: f32) -> Self {
        Self {
            rotation: degrees,
            ..Self::IDENTITY
        }
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Animatable for Transform {
    fn channel_count(&self) -> usize {
        5
    }
    fn write_channels(&self, out: &mut [f32; MAX_CHANNELS]) {
        out[0] = self.translate.x;
        out[1] = self.translate.y;
        out[2] = self.scale_x;
        out[3] = self.scale_y;
        out[4] = self.rotation;
    }
    fn from_channels(channels: &[f32; MAX_CHANNELS], _: &Self) -> Self {
        Self {
            translate: Point::new(channels[0], channels[1]),
            scale_x: channels[2],
            scale_y: channels[3],
            rotation: channels[4],
        }
    }
}
