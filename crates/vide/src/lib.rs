//! Vide is a retained-mode desktop UI framework for Rust, rendered with Vulkan.
//!
//! Build an interface once from widgets such as [`column()`], [`text`] and
//! [`button`]. Keep state in [`Signal`]s and bind properties to them; Vide
//! updates and redraws only what changed.
//!
//! To install the framework and create a project, start with the
//! [documentation index](https://github.com/FirestormFMD/Vide/blob/main/docs/README.md)
//! and the [Vide Book](https://github.com/FirestormFMD/Vide/blob/main/docs/book/src/SUMMARY.md).
//! [Architecture](https://github.com/FirestormFMD/Vide/blob/main/docs/architecture.md)
//! describes the crates, frame loop and Vulkan renderer.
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
//! - [`row`], [`column()`], [`grid`] and [`stack`] arrange children. Every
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

mod access;
mod app;
mod canvas;
mod error;
mod input;
mod runner;

pub use app::{App, WindowOptions};
pub use canvas::Canvas;
pub use error::{Error, Result};
pub use vide_3d::{Model, Orbit, OrthoView, load_obj};
pub use vide_core::{
    Accessibility, Align, Animatable, AnimationHandle, AnyElement, Available, Bevel, Breakpoint,
    ChromeCapabilities, ClickEvent, ColorScheme, Container, ControlLook, Cursor, Cx, Decorations,
    Easing, Element, Event, EventCx, Handle, ImeEvent, Insets, IntoElement, IntoProp, IntoValue,
    Invalidate, Justify, Key, KeyEvent, Length, MeasureCx, Memo, Modifiers, Motion, OverlayId,
    PaintCx, ParseShortcutError, Phase, PointerButton, PointerEvent, Prop, Repeat, Role, Shortcut,
    ShortcutConvention, Show, Signal, Spring, Style, TaskHandle, TextInputEvent, Theme,
    ThemePreference, Timeline, Track, Transform, Transition, WheelEvent, Widget, WidgetId,
    WidgetState, WindowChrome, WindowCommand, WindowControl, WindowShadow, column, component,
    empty, for_each, grid, palette, percent, row, show, spacer, stack, untracked,
};
pub use vide_html::{
    Document, FetchError, FetchLimits, Fetched, Inline, Node, fetch, parse_html, resolve_url,
};
pub use vide_media::{
    ImageCache, ImageLimits, ImageSource, PlaybackState, VideoBackend, VideoCapabilities,
    VideoError, VideoFrameData, VideoPlayerHandle, decode_path,
};
pub use vide_platform::{FileFilter, pick_folder, pick_open_file, pick_save_file};
pub use vide_scene::{
    Border, Brush, Camera, Color, Corners, Gradient, GradientKind, GradientStop, ImageDraw, Layer,
    Lighting, MAX_GRADIENT_STOPS, MAX_TEXTURE_SIZE, ParseColorError, PhysicalSize, PixelRect,
    Point, Projection, Quad, Rect, SceneModel, ShadeMode, Shadow, Size, Texture, TextureError,
    VideoDraw, ViewportDraw,
};
pub use vide_text::{
    FontFamily, LineInfo, RichText, TextAlign, TextLayout, TextOptions, TextStyle,
};
pub use vide_vulkan::PowerPreference;
pub use vide_widgets::{
    BrowserStatus, Button, ButtonExt, Chart, ChartExt, ChartKind, ChartSeries, CheckBox, Date,
    ImageExt, ImageView, MenuItem, ModelExt, ModelProjection, ModelView, ObjectFit, Progress,
    Radio, ScrollView, Slider, SliderExt, Switch, Tab, TableColumn, TableSort, Text, TextExt,
    TextField, TextFieldExt, TitleBar, TreeNode, Video, VideoExt, VirtualList, accordion, badge,
    banner, bar_chart, breadcrumbs, browser, button, card, checkbox, chrome_shell, combo_box,
    context_menu, date_picker, dialog, drop_target, dropdown, group_box, html_view, icon_button,
    image, line_chart, menu, menu_bar, model_cube, model_file, model_view, number_field,
    pagination, pie_chart, progress, radio, radio_group, rich_text, scroll_view, separator, slider,
    spinner, split_pane, status_bar, switch, tab, table, tabs, text, text_area, text_field,
    title_bar, toast, toolbar, tooltip, tree_view, video, video_player, video_player_with,
    video_with, virtual_list,
};
pub use vide_widgets::{DataColumn, DataTable, TableRows, data_table};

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
        build: impl FnOnce(crate::Cx) -> E,
    ) -> TestUi {
        TestUi::with_config(
            UiConfig {
                size: options.inner_size(),
                background: options.background_color(),
                decorations: options.decoration_mode(),
                ..UiConfig::default()
            },
            build,
        )
    }
}

/// The types most applications need, for `use vide::prelude::*;`.
pub mod prelude {
    pub use crate::{
        Align, Animatable, AnimationHandle, AnyElement, App, Bevel, Breakpoint, ButtonExt, Canvas,
        ChartExt, ChartSeries, Color, ColorScheme, ControlLook, Corners, Cx, Date, Decorations,
        Easing, Element, FontFamily, Gradient, Handle, ImageDraw, ImageExt, ImageSource, Insets,
        IntoElement, Justify, Key, Layer, Length, Memo, MenuItem, ModelExt, ModelProjection,
        Motion, ObjectFit, OrthoView, Point, PowerPreference, Quad, Rect, Repeat, RichText, Role,
        Shadow, Shortcut, Signal, Size, SliderExt, Spring, Tab, TableColumn, TextAlign, TextExt,
        TextFieldExt, TextOptions, TextStyle, Texture, Theme, ThemePreference, Timeline, Track,
        Transform, Transition, TreeNode, VideoExt, WindowControl, WindowOptions, WindowShadow,
        accordion, badge, banner, bar_chart, breadcrumbs, browser, button, card, checkbox, column,
        combo_box, component, context_menu, date_picker, dialog, drop_target, dropdown, empty,
        for_each, grid, group_box, html_view, icon_button, image, line_chart, menu, menu_bar,
        model_cube, model_file, model_view, number_field, pagination, palette, percent,
        pick_folder, pick_open_file, pick_save_file, pie_chart, progress, radio, radio_group,
        rich_text, row, scroll_view, separator, show, slider, spacer, spinner, split_pane, stack,
        status_bar, switch, tab, table, tabs, text, text_area, text_field, title_bar, toast,
        toolbar, tooltip, tree_view, video, video_player, virtual_list,
    };
    pub use crate::{DataColumn, DataTable, TableSort, data_table};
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
