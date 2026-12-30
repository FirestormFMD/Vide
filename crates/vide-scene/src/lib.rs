//! Backend-neutral description of what Vide draws.
//!
//! This crate holds the types shared between the UI core and the renderer:
//! [`Color`], [`PhysicalSize`] and [`DisplayList`]. It knows nothing about
//! Vulkan or windows.
//!
//! ```
//! use vide_scene::{Color, DisplayList, PhysicalSize};
//!
//! let list = DisplayList::new(Color::hex(0x00EACA));
//! let size = PhysicalSize::new(640, 480);
//! assert_eq!(list.background(), Color::rgb(0, 234, 202));
//! assert!(!size.is_empty());
//! ```

#![forbid(unsafe_code)]

mod color;
mod geometry;

pub use color::{Color, ParseColorError};
pub use geometry::PhysicalSize;

/// An owned description of one frame's contents.
///
/// A display list is plain data with no ties to a GPU or a window, so it can
/// be built on one thread and rendered on another. For now it holds only the
/// background color; draw commands arrive with the 2D renderer.
///
/// ```
/// use vide_scene::{Color, DisplayList};
///
/// let mut list = DisplayList::new(Color::BLACK);
/// list.set_background(Color::WHITE);
/// assert_eq!(list.background(), Color::WHITE);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayList {
    background: Color,
}

impl DisplayList {
    /// Creates an empty display list filled with `background`.
    pub const fn new(background: Color) -> Self {
        Self { background }
    }

    /// Returns the color the frame is cleared to.
    pub const fn background(&self) -> Color {
        self.background
    }

    /// Replaces the color the frame is cleared to.
    pub fn set_background(&mut self, background: Color) {
        self.background = background;
    }
}

impl Default for DisplayList {
    /// Creates a display list with an opaque black background.
    fn default() -> Self {
        Self::new(Color::BLACK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_list_is_sendable() {
        fn assert_send<T: Send + Sync + 'static>() {}
        assert_send::<DisplayList>();
    }
}
