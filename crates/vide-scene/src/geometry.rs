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
