use std::fmt;
use std::str::FromStr;

use color::{AlphaColor, Srgb};

/// An sRGB color with straight (non-premultiplied) alpha.
///
/// Components are stored as `f32` values in the range `0.0..=1.0`.
///
/// ```
/// use vide_scene::Color;
///
/// let accent = Color::hex(0x00EACA);
/// assert_eq!(accent, Color::rgb(0, 234, 202));
/// assert_eq!("#00EACA".parse::<Color>(), Ok(accent));
/// assert_eq!(accent.with_alpha(0.5).to_rgba8(), [0, 234, 202, 128]);
/// ```
#[derive(Clone, Copy, PartialEq)]
pub struct Color(AlphaColor<Srgb>);

impl Color {
    /// Opaque black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Opaque white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// Creates an opaque color from 8-bit sRGB components.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(AlphaColor::from_rgb8(r, g, b))
    }

    /// Creates a color from 8-bit sRGB components and alpha.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(AlphaColor::from_rgba8(r, g, b, a))
    }

    /// Creates an opaque color from a `0xRRGGBB` literal.
    ///
    /// Bits above the lowest 24 are ignored.
    pub const fn hex(rgb: u32) -> Self {
        Self::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }

    /// Creates a color from floating-point sRGB components.
    ///
    /// Each component is clamped to `0.0..=1.0`, and NaN becomes `0.0`.
    pub fn from_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self(AlphaColor::new([r, g, b, a].map(sanitize)))
    }

    /// Returns this color with its alpha replaced.
    ///
    /// The alpha is clamped to `0.0..=1.0`, and NaN becomes `0.0`.
    pub fn with_alpha(self, alpha: f32) -> Self {
        Self(self.0.with_alpha(sanitize(alpha)))
    }

    /// Returns the `[r, g, b, a]` components as floats in `0.0..=1.0`.
    pub const fn to_f32(self) -> [f32; 4] {
        self.0.components
    }

    /// Returns the `[r, g, b, a]` components with color premultiplied by alpha.
    ///
    /// This is the form the renderer works in.
    pub const fn to_premultiplied_f32(self) -> [f32; 4] {
        self.0.premultiply().components
    }

    /// Returns the `[r, g, b, a]` components rounded to 8 bits.
    pub fn to_rgba8(self) -> [u8; 4] {
        self.0.to_rgba8().to_u8_array()
    }
}

fn sanitize(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b, a] = self.to_rgba8();
        write!(f, "Color(#{r:02X}{g:02X}{b:02X}{a:02X})")
    }
}

impl FromStr for Color {
    type Err = ParseColorError;

    /// Parses any CSS color string, such as `"#00EACA"`, `"rebeccapurple"`
    /// or `"oklch(70% 0.1 200)"`.
    ///
    /// Colors outside the sRGB gamut are clipped into it.
    ///
    /// # Errors
    ///
    /// Returns [`ParseColorError`] when the text is not a valid CSS color.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parsed = color::parse_color(s).map_err(|_| ParseColorError(s.to_owned()))?;
        let [r, g, b, a] = parsed.to_alpha_color::<Srgb>().components;
        Ok(Self::from_f32(r, g, b, a))
    }
}

/// The error returned when a string cannot be parsed as a [`Color`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseColorError(String);

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is not a valid color", self.0)
    }
}

impl std::error::Error for ParseColorError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_round_trip() {
        for v in 0..=255u8 {
            let c = Color::rgba(v, 255 - v, v / 2, v);
            assert_eq!(c.to_rgba8(), [v, 255 - v, v / 2, v]);
        }
    }

    #[test]
    fn hex_matches_rgb() {
        assert_eq!(Color::hex(0x123456), Color::rgb(0x12, 0x34, 0x56));
    }

    #[test]
    fn floats_are_sanitized() {
        let c = Color::from_f32(f32::NAN, 2.0, -1.0, f32::INFINITY);
        assert_eq!(c.to_f32(), [0.0, 1.0, 0.0, 1.0]);
    }

    #[test]
    fn premultiplies() {
        let c = Color::from_f32(1.0, 0.5, 0.0, 0.5);
        assert_eq!(c.to_premultiplied_f32(), [0.5, 0.25, 0.0, 0.5]);
    }

    #[test]
    fn parses_css_colors() {
        assert_eq!("red".parse(), Ok(Color::rgb(255, 0, 0)));
        assert_eq!(
            "rgb(0 0 255 / 50%)".parse::<Color>().unwrap().to_rgba8(),
            [0, 0, 255, 128]
        );
        assert!("not a color".parse::<Color>().is_err());
    }
}
