//! Vide is a retained-mode desktop UI framework for Rust, rendered with Vulkan.
//!
//! This early version opens windows and fills them with a background color.
//! Widgets, layout and text are still to come.
//!
//! # Quick start
//!
//! ```no_run
//! use vide::prelude::*;
//!
//! fn main() -> vide::Result<()> {
//!     App::new("Hello")
//!         .window(
//!             WindowOptions::new("Hello, Vide")
//!                 .size(640, 400)
//!                 .background(Color::hex(0x12262B)),
//!         )
//!         .run()
//! }
//! ```
//!
//! [`App`] is the entry point. Describe each window with [`WindowOptions`]
//! and call [`App::run`] from the main thread.

#![forbid(unsafe_code)]

mod app;
mod error;
mod runner;

pub use app::{App, WindowOptions};
pub use error::{Error, Result};
pub use vide_scene::{Color, ParseColorError};
pub use vide_vulkan::PowerPreference;

/// The types most applications need, for `use vide::prelude::*;`.
pub mod prelude {
    pub use crate::{App, Color, PowerPreference, WindowOptions};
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

    /// Opens the app's windows, resizes the first one and closes them all.
    pub fn run_lifecycle(app: crate::App) -> crate::Result<LifecycleReport> {
        crate::runner::run(app, true)
    }
}
