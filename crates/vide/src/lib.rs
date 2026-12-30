//! Vide is a retained-mode desktop UI framework for Rust, rendered with Vulkan.
//!
//! Build an interface once from widgets such as [`column`], [`text`] and
//! [`button`]. Keep state in [`Signal`]s and bind properties to them; Vide
//! updates and redraws only what changed.
//!
//! # Quick start
//!
//! ```no_run
//! use vide::prelude::*;
//!
//! fn main() -> vide::Result<()> {
//!     App::new("Counter")
//!         .window(WindowOptions::new("Counter").size(480, 320), |cx| {
//!             let count = cx.signal(0);
//!             column()
//!                 .padding(24)
//!                 .gap(12)
//!                 .center()
//!                 .child(text(move || format!("Count: {}", count.get())).font_size(28))
//!                 .child(
//!                     button("Add one")
//!                         .primary()
//!                         .on_click(move |_| count.update(|c| *c += 1)),
//!                 )
//!         })
//!         .run()
//! }
//! ```
//!
//! # Overview
//!
//! - [`App`] and [`WindowOptions`] open windows.
//! - [`row`], [`column`], [`grid`] and [`stack`] arrange children. Every
//!   [`Element`] shares the same layout, style and event methods.
//! - [`Signal`], [`Memo`] and [`Prop`] connect state to properties.
//!   [`show`] and [`for_each`] add and remove content.
//! - [`Handle`] changes one widget directly.
//! - [`Widget`] is the trait for custom widgets. See [`custom`].
//! - [`Canvas`] draws static content without widgets.
//!
//! # Features
//!
//! - `test`: exposes the headless test harness in the `vide::test` module.

#![forbid(unsafe_code)]

mod app;
mod canvas;
mod error;
mod input;
mod runner;

pub use app::{App, WindowOptions};
pub use canvas::Canvas;
pub use error::{Error, Result};
pub use vide_core::{
    Accessibility, Align, AnyElement, Available, ClickEvent, Container, Cursor, Cx, Element, Event,
    EventCx, Handle, Insets, IntoElement, IntoProp, IntoValue, Invalidate, Justify, Key, KeyEvent,
    Length, MeasureCx, Memo, Modifiers, PaintCx, ParseShortcutError, Phase, PointerButton,
    PointerEvent, Prop, Role, Shortcut, ShortcutConvention, Show, Signal, Style, TaskHandle, Track,
    WheelEvent, Widget, WidgetId, WidgetState, column, component, empty, for_each, grid, palette,
    percent, row, show, spacer, stack, untracked,
};
pub use vide_scene::{
    Border, Brush, Color, Corners, Gradient, GradientKind, GradientStop, ImageDraw,
    MAX_GRADIENT_STOPS, MAX_TEXTURE_SIZE, ParseColorError, PhysicalSize, PixelRect, Point, Quad,
    Rect, Shadow, Size, Texture, TextureError,
};
pub use vide_text::{
    FontFamily, LineInfo, RichText, TextAlign, TextLayout, TextOptions, TextStyle,
};
pub use vide_vulkan::PowerPreference;
pub use vide_widgets::{Button, ButtonExt, Text, TextExt, button, rich_text, text};

/// Everything needed to write a custom widget.
///
/// ```
/// use vide::custom::*;
/// use vide::prelude::*;
///
/// struct Meter(f32);
///
/// impl Widget for Meter {
///     fn measure(&mut self, _: &mut MeasureCx<'_>) -> Size {
///         Size::new(120.0, 8.0)
///     }
///
///     fn paint(&mut self, cx: &mut PaintCx<'_>) {
///         let mut bar = cx.bounds();
///         cx.quad(Quad::new(bar, palette::RAISED).radius(4.0));
///         bar.width *= self.0;
///         cx.quad(Quad::new(bar, palette::ACCENT).radius(4.0));
///     }
///
///     fn accessibility(&self, info: &mut Accessibility) {
///         info.role = Role::ProgressBar;
///         info.value = Some(format!("{:.0}%", self.0 * 100.0));
///     }
/// }
///
/// let meter = Element::new(Meter(0.6)).label("Progress");
/// ```
pub mod custom {
    pub use vide_core::{
        Accessibility, Available, Event, EventCx, Invalidate, MeasureCx, PaintCx, Phase, Prop,
        Style, Widget, WidgetState,
    };
}

/// Headless testing for Vide interfaces. Requires the `test` feature.
#[cfg(feature = "test")]
pub mod test {
    pub use vide_test::{
        Comparison, Image, ScreenshotHarness, TestError, TestUi, Tolerance, UiConfig, WidgetInfo,
        assert_matches_reference, compare,
    };

    /// Builds the content of a window headlessly, with that window's size
    /// and background.
    ///
    /// ```
    /// use vide::prelude::*;
    ///
    /// let options = WindowOptions::new("Demo").size(400, 300);
    /// let mut ui = vide::test::window(&options, |_| column().child(button("OK")));
    /// ui.click("OK");
    /// ```
    pub fn window<E: crate::IntoElement>(
        options: &crate::WindowOptions,
        build: impl FnOnce(&mut crate::Cx) -> E,
    ) -> TestUi {
        TestUi::with_config(
            UiConfig {
                size: options.inner_size(),
                background: options.background_color(),
                ..UiConfig::default()
            },
            build,
        )
    }
}

/// The types most applications need, for `use vide::prelude::*;`.
pub mod prelude {
    pub use crate::{
        Align, AnyElement, ButtonExt, Cx, Element, Handle, Insets, IntoElement, Justify, Key,
        Length, Memo, Role, Shortcut, Signal, TextExt, Track, button, column, component, empty,
        for_each, grid, palette, percent, rich_text, row, show, spacer, stack, text,
    };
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
        /// Frames produced by widget trees.
        pub ui_frames: u64,
        /// Widget frames produced while the app sat idle.
        pub idle_frames: u32,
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
