use crate::{Color, Point};

/// The most color stops a [`Gradient`] keeps.
pub const MAX_GRADIENT_STOPS: usize = 64;

/// What fills a shape: a solid color or a gradient.
///
/// Methods that take a brush also accept a [`Color`] or a [`Gradient`].
///
/// ```
/// use vide_scene::{Brush, Color};
///
/// assert_eq!(Brush::from(Color::WHITE), Brush::Solid(Color::WHITE));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Brush {
    /// One flat color.
    Solid(Color),
    /// A smooth blend between colors.
    Gradient(Gradient),
}

impl Brush {
    /// Returns this brush with every color's alpha multiplied by `opacity`.
    ///
    /// ```
    /// use vide_scene::{Brush, Color};
    ///
    /// let faded = Brush::from(Color::WHITE).faded(0.5);
    /// assert_eq!(faded, Brush::Solid(Color::WHITE.with_alpha(0.5)));
    /// ```
    pub fn faded(&self, opacity: f32) -> Self {
        let fade = |c: Color| c.with_alpha(c.to_f32()[3] * opacity);
        match self {
            Self::Solid(c) => Self::Solid(fade(*c)),
            Self::Gradient(g) => Self::Gradient(Gradient {
                kind: g.kind,
                stops: g
                    .stops
                    .iter()
                    .map(|s| GradientStop {
                        offset: s.offset,
                        color: fade(s.color),
                    })
                    .collect(),
            }),
        }
    }
}

impl From<Color> for Brush {
    fn from(color: Color) -> Self {
        Self::Solid(color)
    }
}

impl From<Gradient> for Brush {
    fn from(gradient: Gradient) -> Self {
        Self::Gradient(gradient)
    }
}

/// One color at a position along a [`Gradient`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// Position from `0.0` (start) to `1.0` (end).
    pub offset: f32,
    /// Color at that position.
    pub color: Color,
}

/// The shape of a [`Gradient`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientKind {
    /// Colors change along a line through the center of the shape.
    Linear {
        /// Direction in degrees, clockwise from straight up, as in CSS:
        /// `90.0` runs left to right and `180.0` top to bottom.
        angle: f32,
    },
    /// Colors spread outward from a center point.
    Radial {
        /// Center as a fraction of the shape's size; `(0.5, 0.5)` is the middle.
        center: Point,
        /// Radius as a fraction of the shape's width and height.
        radius: Point,
    },
}

/// A linear or radial blend between colors.
///
/// Gradients are positioned relative to the shape they fill. Colors are
/// blended in sRGB space with premultiplied alpha, as browsers do.
///
/// ```
/// use vide_scene::{Color, Gradient};
///
/// let sky = Gradient::linear(180.0, Color::hex(0x1E3A8A), Color::hex(0x93C5FD));
/// let rainbow = Gradient::linear_stops(
///     90.0,
///     [(0.0, Color::hex(0xFF0000)), (0.5, Color::hex(0x00FF00)), (1.0, Color::hex(0x0000FF))],
/// );
/// assert_eq!(sky.stops().len(), 2);
/// assert_eq!(rainbow.stops()[1].offset, 0.5);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    kind: GradientKind,
    stops: Vec<GradientStop>,
}

impl Gradient {
    /// Creates a linear gradient from `from` to `to`.
    ///
    /// `angle` is in degrees clockwise from straight up: `90.0` runs left to
    /// right and `180.0` runs top to bottom.
    pub fn linear(angle: f32, from: Color, to: Color) -> Self {
        Self::linear_stops(angle, [(0.0, from), (1.0, to)])
    }

    /// Creates a linear gradient through any number of `(offset, color)` stops.
    pub fn linear_stops(angle: f32, stops: impl IntoIterator<Item = (f32, Color)>) -> Self {
        Self::new(GradientKind::Linear { angle }, stops)
    }

    /// Creates a radial gradient from `inner` at the center to `outer` at
    /// the edges of the shape.
    pub fn radial(inner: Color, outer: Color) -> Self {
        Self::radial_stops([(0.0, inner), (1.0, outer)])
    }

    /// Creates a centered radial gradient through any number of stops.
    pub fn radial_stops(stops: impl IntoIterator<Item = (f32, Color)>) -> Self {
        Self::new(
            GradientKind::Radial {
                center: Point::new(0.5, 0.5),
                radius: Point::new(0.5, 0.5),
            },
            stops,
        )
    }

    /// Creates a gradient of any kind.
    ///
    /// Offsets are clamped to `0.0..=1.0` and sorted. Only the first
    /// [`MAX_GRADIENT_STOPS`] stops are kept. A gradient without stops is
    /// transparent.
    pub fn new(kind: GradientKind, stops: impl IntoIterator<Item = (f32, Color)>) -> Self {
        let mut stops: Vec<_> = stops
            .into_iter()
            .take(MAX_GRADIENT_STOPS)
            .map(|(offset, color)| GradientStop {
                offset: if offset.is_nan() {
                    0.0
                } else {
                    offset.clamp(0.0, 1.0)
                },
                color,
            })
            .collect();
        stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        Self { kind, stops }
    }

    /// Returns the shape of the gradient.
    pub fn kind(&self) -> GradientKind {
        self.kind
    }

    /// Returns the stops in ascending order.
    pub fn stops(&self) -> &[GradientStop] {
        &self.stops
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_are_normalized() {
        let g = Gradient::linear_stops(
            0.0,
            [
                (2.0, Color::WHITE),
                (-1.0, Color::BLACK),
                (0.5, Color::BLACK),
            ],
        );
        let offsets: Vec<_> = g.stops().iter().map(|s| s.offset).collect();
        assert_eq!(offsets, [0.0, 0.5, 1.0]);
        let many = Gradient::radial_stops((0..100).map(|i| (i as f32 / 100.0, Color::WHITE)));
        assert_eq!(many.stops().len(), MAX_GRADIENT_STOPS);
    }
}
