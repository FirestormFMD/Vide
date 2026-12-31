//! Vide is a retained-mode desktop UI framework for Rust, rendered with Vulkan.
//!
//! This early version opens windows and draws shapes, images and text on a
//! [`Canvas`]. Widgets and automatic layout are still to come.
//!
//! # Quick start
//!
//! ```no_run
//! use vide::prelude::*;
//!
//! fn main() -> vide::Result<()> {
//!     App::new("Hello")
//!         .canvas_window(
//!             WindowOptions::new("Hello, Vide")
//!                 .size(640, 400)
//!                 .background(Color::hex(0x12262B)),
//!             |canvas| {
//!                 let style = TextStyle::new().size(28.0).bold();
//!                 canvas.text_centered("Hello, Vide", canvas.bounds(), &style);
//!             },
//!         )
//!         .run()
//! }
//! ```
//!
//! [`App`] is the entry point. Describe each window with [`WindowOptions`]
//! and call [`App::run`] from the main thread. [`App::canvas_window`] draws
//! content with [`Quad`], [`Gradient`], [`Shadow`], [`Texture`] and
//! [`TextStyle`].

#![forbid(unsafe_code)]

mod app;
mod canvas;
mod error;
mod runner;

pub use app::{App, WindowOptions};
pub use canvas::Canvas;
pub use error::{Error, Result};
pub use vide_scene::{
    Border, Brush, Color, Corners, Gradient, GradientKind, GradientStop, ImageDraw,
    MAX_GRADIENT_STOPS, MAX_TEXTURE_SIZE, ParseColorError, PhysicalSize, PixelRect, Point, Quad,
    Rect, Shadow, Size, Texture, TextureError,
};
pub use vide_text::{
    FontFamily, LineInfo, RichText, TextAlign, TextLayout, TextOptions, TextStyle,
};
pub use vide_vulkan::PowerPreference;

/// The types most applications need, for `use vide::prelude::*;`.
pub mod prelude {
    pub use crate::{
        App, Canvas, Color, Corners, FontFamily, Gradient, ImageDraw, Point, PowerPreference, Quad,
        Rect, RichText, Shadow, Size, TextAlign, TextOptions, TextStyle, Texture, WindowOptions,
    };
}

/// Hooks for Vide's own integration tests. Not part of the public API.
#[doc(hidden)]
pub mod testing {
    /// What a lifecycle self-test observed.
    #[derive(Debug, Default)]
    pub struct LifecycleReport {
        /// Frames presented across all windows.
        pub frames_presented: u32,
        /// Whether a swapchain was rebuilt at a new size.
        pub resized: bool,
        /// Whether the validation layer was active.
        pub validation_enabled: bool,
        /// Errors reported by the validation layer.
        pub validation_errors: Vec<String>,
    }

    /// Runs a drawing function without a window, using only the bundled
    /// font, and returns the display list and its size in pixels.
    pub fn paint(
        options: &crate::WindowOptions,
        scale: f32,
        draw: impl FnOnce(&mut crate::Canvas),
    ) -> (vide_scene::DisplayList, vide_scene::PhysicalSize) {
        let logical = crate::Size::new(options.config.width as f32, options.config.height as f32);
        let pixels = logical.to_physical(scale);
        let text = std::rc::Rc::new(std::cell::RefCell::new(
            vide_text::TextSystem::without_system_fonts(),
        ));
        let mut canvas = crate::Canvas::for_pixels(pixels, scale, options.background, text);
        draw(&mut canvas);
        (canvas.into_list(), pixels)
    }

    /// Opens the app's windows, resizes the first one and closes them all.
    pub fn run_lifecycle(app: crate::App) -> crate::Result<LifecycleReport> {
        crate::runner::run(app, true)
    }
}
