/// A width and height measured in physical (device) pixels.
///
/// ```
/// use vide_scene::PhysicalSize;
///
/// let size = PhysicalSize::new(800, 600);
/// assert_eq!(size.area(), 480_000);
/// assert!(PhysicalSize::new(0, 600).is_empty());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PhysicalSize {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

impl PhysicalSize {
    /// Creates a size from a width and a height.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Returns `true` when either dimension is zero.
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Returns the number of pixels covered.
    pub const fn area(self) -> u64 {
        self.width as u64 * self.height as u64
    }
}

/// A position in logical pixels, measured from the top left.
///
/// `x` grows to the right and `y` grows downward.
///
/// ```
/// use vide_scene::Point;
///
/// assert_eq!(Point::new(10.0, 20.0).offset(5.0, -5.0), Point::new(15.0, 15.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Distance from the left edge.
    pub x: f32,
    /// Distance from the top edge.
    pub y: f32,
}

impl Point {
    /// The origin, `(0, 0)`.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// Creates a point.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Returns this point moved by `dx` and `dy`.
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }
}

impl From<(f32, f32)> for Point {
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x, y)
    }
}

/// A width and height in logical pixels.
///
/// ```
/// use vide_scene::{PhysicalSize, Size};
///
/// assert_eq!(Size::new(100.0, 50.0).to_physical(1.5), PhysicalSize::new(150, 75));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Width in logical pixels.
    pub width: f32,
    /// Height in logical pixels.
    pub height: f32,
}

impl Size {
    /// Creates a size.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// Converts to physical pixels at `scale`, rounding to the nearest pixel.
    pub fn to_physical(self, scale: f32) -> PhysicalSize {
        PhysicalSize::new(
            (self.width * scale).round() as u32,
            (self.height * scale).round() as u32,
        )
    }

    /// Converts a physical size to logical pixels at `scale`.
    pub fn from_physical(size: PhysicalSize, scale: f32) -> Self {
        Self::new(size.width as f32 / scale, size.height as f32 / scale)
    }
}

/// An axis-aligned rectangle in logical pixels.
///
/// ```
/// use vide_scene::Rect;
///
/// let card = Rect::new(20.0, 20.0, 200.0, 100.0);
/// assert_eq!(card.inset(10.0), Rect::new(30.0, 30.0, 180.0, 80.0));
/// assert!(card.contains((100.0, 50.0)));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// Creates a rectangle from its top-left corner and size.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a rectangle from its top-left corner and a [`Size`].
    pub const fn from_origin_size(origin: Point, size: Size) -> Self {
        Self::new(origin.x, origin.y, size.width, size.height)
    }

    /// Returns the top-left corner.
    pub const fn origin(self) -> Point {
        Point::new(self.x, self.y)
    }

    /// Returns the size.
    pub const fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    /// Returns the right edge.
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// Returns the bottom edge.
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// Returns the center point.
    pub fn center(self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Returns `true` when the rectangle covers no area.
    pub fn is_empty(self) -> bool {
        !(self.width > 0.0 && self.height > 0.0)
    }

    /// Returns `true` if `point` lies inside the rectangle.
    pub fn contains(self, point: impl Into<Point>) -> bool {
        let p = point.into();
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Shrinks every side by `amount`. A negative amount grows the rectangle.
    ///
    /// The result never has a negative width or height.
    pub fn inset(self, amount: f32) -> Self {
        let width = (self.width - 2.0 * amount).max(0.0);
        let height = (self.height - 2.0 * amount).max(0.0);
        Self::new(
            self.x + (self.width - width) / 2.0,
            self.y + (self.height - height) / 2.0,
            width,
            height,
        )
    }

    /// Returns this rectangle moved by `dx` and `dy`.
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.width, self.height)
    }

    /// Returns the overlapping area of two rectangles, which may be empty.
    pub fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self::new(
            x,
            y,
            (self.right().min(other.right()) - x).max(0.0),
            (self.bottom().min(other.bottom()) - y).max(0.0),
        )
    }
}

/// A radius for each corner of a rectangle, in logical pixels.
///
/// A single `f32` converts into equal radii, so most methods accept either.
///
/// ```
/// use vide_scene::Corners;
///
/// let tab = Corners::top(8.0);
/// assert_eq!(tab.top_left, 8.0);
/// assert_eq!(tab.bottom_left, 0.0);
/// assert_eq!(Corners::from(4.0), Corners::all(4.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    /// Radius of the top-left corner.
    pub top_left: f32,
    /// Radius of the top-right corner.
    pub top_right: f32,
    /// Radius of the bottom-right corner.
    pub bottom_right: f32,
    /// Radius of the bottom-left corner.
    pub bottom_left: f32,
}

impl Corners {
    /// Square corners.
    pub const ZERO: Self = Self::all(0.0);

    /// Creates corners with individual radii, clockwise from the top left.
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    /// Uses one radius for every corner.
    pub const fn all(radius: f32) -> Self {
        Self::new(radius, radius, radius, radius)
    }

    /// Rounds only the two top corners.
    pub const fn top(radius: f32) -> Self {
        Self::new(radius, radius, 0.0, 0.0)
    }

    /// Rounds only the two bottom corners.
    pub const fn bottom(radius: f32) -> Self {
        Self::new(0.0, 0.0, radius, radius)
    }

    /// Returns the radii clockwise from the top left.
    pub const fn to_array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    /// Applies `f` to every radius.
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        let [a, b, c, d] = self.to_array().map(f);
        Self::new(a, b, c, d)
    }

    /// Returns `true` if no corner is rounded.
    pub fn is_zero(self) -> bool {
        self.to_array().iter().all(|&r| r <= 0.0 || r.is_nan())
    }

    /// Limits every radius to half the shorter side of `size`.
    ///
    /// Negative and non-finite radii become zero.
    pub fn fit(self, size: Size) -> Self {
        let max = (size.width.min(size.height) / 2.0).max(0.0);
        self.map(|r| {
            if r.is_finite() {
                r.clamp(0.0, max)
            } else {
                0.0
            }
        })
    }
}

impl From<f32> for Corners {
    fn from(radius: f32) -> Self {
        Self::all(radius)
    }
}

/// An integer rectangle in physical pixels, used to address texels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PixelRect {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

impl PixelRect {
    /// Creates a pixel rectangle.
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns the size.
    pub const fn size(self) -> PhysicalSize {
        PhysicalSize::new(self.width, self.height)
    }

    /// Returns `true` if this rectangle lies entirely inside `size`.
    pub fn fits_in(self, size: PhysicalSize) -> bool {
        u64::from(self.x) + u64::from(self.width) <= u64::from(size.width)
            && u64::from(self.y) + u64::from(self.height) <= u64::from(size.height)
    }

    /// Returns the smallest rectangle covering both.
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self::new(x, y, right - x, bottom - y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_shrink_to_fit() {
        let fitted = Corners::all(100.0).fit(Size::new(200.0, 50.0));
        assert_eq!(fitted, Corners::all(25.0));
        let cleaned = Corners::new(f32::NAN, -3.0, 5.0, f32::INFINITY).fit(Size::new(20.0, 20.0));
        assert_eq!(cleaned, Corners::new(0.0, 0.0, 5.0, 0.0));
    }

    #[test]
    fn rect_operations() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(
            a.intersect(Rect::new(5.0, 5.0, 10.0, 10.0)),
            Rect::new(5.0, 5.0, 5.0, 5.0)
        );
        assert!(a.intersect(a.offset(20.0, 0.0)).is_empty());
        assert!(a.inset(8.0).is_empty());
        assert_eq!(a.inset(-2.0), Rect::new(-2.0, -2.0, 14.0, 14.0));
    }
}
