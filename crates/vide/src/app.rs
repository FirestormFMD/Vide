use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use vide_core::{AnyElement, Cx, IntoElement};
use vide_platform::WindowConfig;

use crate::canvas::Painter;
use crate::{Canvas, Color, Error, PowerPreference, Result};

/// Largest accepted window side in logical pixels.
const MAX_SIDE: u32 = 16384;

/// A Vide application: its windows and startup settings.
///
/// ```no_run
/// use vide::prelude::*;
///
/// # fn main() -> vide::Result<()> {
/// App::new("My app")
///     .power_preference(PowerPreference::HighPerformance)
///     .window(WindowOptions::new("My app"), |_| text("Hello"))
///     .run()
/// # }
/// ```
#[derive(Debug)]
pub struct App {
    pub(crate) name: String,
    pub(crate) windows: Vec<WindowOptions>,
    /// Contents parallel to `windows`.
    pub(crate) contents: Vec<Content>,
    pub(crate) fonts: Vec<Arc<[u8]>>,
    pub(crate) pipeline_cache: bool,
    pub(crate) power_preference: PowerPreference,
    pub(crate) error_dialog: bool,
}

impl App {
    /// Creates an application with the given name and no windows.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            windows: Vec::new(),
            contents: Vec::new(),
            fonts: Vec::new(),
            pipeline_cache: true,
            power_preference: PowerPreference::default(),
            error_dialog: true,
        }
    }

    /// Adds a window to open at startup, filled with the widgets `build`
    /// returns.
    ///
    /// `build` runs once, when the window opens. Later changes come from
    /// signals and handles. The returned widget fills the window unless it
    /// sets its own size. The application exits when its last window closes.
    ///
    /// ```no_run
    /// use vide::prelude::*;
    ///
    /// # fn main() -> vide::Result<()> {
    /// App::new("Counter")
    ///     .window(WindowOptions::new("Counter").size(320, 200), |cx| {
    ///         let count = cx.signal(0);
    ///         column()
    ///             .center()
    ///             .gap(12)
    ///             .child(text(move || format!("Count: {}", count.get())))
    ///             .child(button("Add one").on_click(move |_| count.update(|c| *c += 1)))
    ///     })
    ///     .run()
    /// # }
    /// ```
    pub fn window<E: IntoElement>(
        mut self,
        options: WindowOptions,
        build: impl FnOnce(Cx) -> E + 'static,
    ) -> Self {
        self.windows.push(options);
        self.contents
            .push(Content::Widgets(Builder(Box::new(move |cx| {
                build(cx).into_element()
            }))));
        self
    }

    /// Adds a window whose contents are drawn by `draw`.
    ///
    /// `draw` runs when the window opens and again whenever its size or
    /// scale factor changes. Between those calls the window keeps showing
    /// the same picture and costs nothing.
    ///
    /// ```no_run
    /// use vide::prelude::*;
    ///
    /// # fn main() -> vide::Result<()> {
    /// App::new("Drawing")
    ///     .canvas_window(WindowOptions::new("Drawing"), |canvas| {
    ///         canvas.text_centered("Hello", canvas.bounds(), &TextStyle::new().size(32.0));
    ///     })
    ///     .run()
    /// # }
    /// ```
    pub fn canvas_window(
        mut self,
        options: WindowOptions,
        draw: impl FnMut(&mut Canvas) + 'static,
    ) -> Self {
        self.windows.push(options);
        self.contents
            .push(Content::Canvas(Painter(Rc::new(RefCell::new(draw)))));
        self
    }

    /// Adds a TrueType or OpenType font for use with
    /// [`FontFamily::named`](crate::FontFamily::named).
    ///
    /// ```
    /// # use vide::prelude::*;
    /// # let bytes: Vec<u8> = Vec::new();
    /// let app = App::new("Notes").font(bytes);
    /// ```
    pub fn font(mut self, data: impl Into<Arc<[u8]>>) -> Self {
        self.fonts.push(data.into());
        self
    }

    /// Sets whether compiled GPU pipelines are cached on disk between runs.
    ///
    /// Enabled by default. The cache lives in the per-user cache directory
    /// for this application and speeds up later starts.
    pub fn pipeline_cache(mut self, enabled: bool) -> Self {
        self.pipeline_cache = enabled;
        self
    }

    /// Chooses between integrated and discrete GPUs.
    ///
    /// Defaults to [`PowerPreference::LowPower`], which prefers the
    /// integrated GPU.
    pub fn power_preference(mut self, preference: PowerPreference) -> Self {
        self.power_preference = preference;
        self
    }

    /// Sets whether a native dialog explains missing Vulkan support.
    ///
    /// Enabled by default. [`run`](Self::run) returns the error either way.
    /// On Linux the dialog needs `zenity` or `kdialog`.
    pub fn error_dialog(mut self, enabled: bool) -> Self {
        self.error_dialog = enabled;
        self
    }

    /// Opens the windows and runs until the last one closes.
    ///
    /// Call this once, from the main thread. The application sleeps while
    /// nothing changes and redraws only when a window needs it.
    ///
    /// # Errors
    ///
    /// - [`Error::NoWindows`] if no window was added.
    /// - [`Error::InvalidWindow`] if a window size is zero or too large.
    /// - [`Error::Font`] if a font added with [`font`](Self::font) is invalid.
    /// - [`Error::Platform`] if the window system is unavailable, or `run`
    ///   is called off the main thread or more than once.
    /// - [`Error::GraphicsUnsupported`] if Vulkan 1.3 is unavailable.
    /// - [`Error::DeviceLost`] or [`Error::Render`] if rendering fails.
    pub fn run(self) -> Result<()> {
        crate::runner::run(self, false).map(drop)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.windows.is_empty() {
            return Err(Error::NoWindows);
        }
        self.windows.iter().try_for_each(WindowOptions::validate)
    }
}

type BuildFn = dyn FnOnce(Cx) -> AnyElement;

pub(crate) struct Builder(pub Box<BuildFn>);

impl fmt::Debug for Builder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Builder")
    }
}

#[derive(Debug)]
pub(crate) enum Content {
    Widgets(Builder),
    Canvas(Painter),
}

/// Settings for one window.
///
/// ```
/// use vide::prelude::*;
///
/// let options = WindowOptions::new("Settings")
///     .size(720, 480)
///     .min_size(400, 300)
///     .background(Color::hex(0x1B1F24));
/// assert_eq!(options.title(), "Settings");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub(crate) config: WindowConfig,
    pub(crate) background: Color,
    pub(crate) theme: vide_core::ThemePreference,
    pub(crate) decorations: vide_core::Decorations,
    pub(crate) shadow: Option<vide_core::WindowShadow>,
}

impl WindowOptions {
    /// The background used when none is set: a dark slate, `#12181C`.
    pub const DEFAULT_BACKGROUND: Color = Color::hex(0x12181C);

    /// Creates options for a resizable 800 × 600 window.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            config: WindowConfig::new(title),
            background: Self::DEFAULT_BACKGROUND,
            theme: vide_core::ThemePreference::System,
            decorations: vide_core::Decorations::Native,
            shadow: Some(vide_core::WindowShadow::default()),
        }
    }

    /// Sets the initial inner size in logical pixels.
    ///
    /// Logical pixels are scaled by the display's DPI factor. Each side must
    /// be between 1 and 16384.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.config.width = width;
        self.config.height = height;
        self
    }

    /// Sets the smallest inner size the user can resize to, in logical pixels.
    pub fn min_size(mut self, width: u32, height: u32) -> Self {
        self.config.min_size = Some((width, height));
        self
    }

    /// Sets whether the user can resize the window. Defaults to `true`.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.config.resizable = resizable;
        self
    }

    /// Sets the color that fills the window.
    ///
    /// Defaults to [`DEFAULT_BACKGROUND`](Self::DEFAULT_BACKGROUND). Windows
    /// are opaque, so the alpha channel is ignored.
    pub fn background(mut self, color: Color) -> Self {
        self.background = color.with_alpha(1.0);
        self
    }

    /// Returns the initial inner size in logical pixels.
    pub fn inner_size(&self) -> crate::Size {
        crate::Size::new(self.config.width as f32, self.config.height as f32)
    }

    /// Returns the background color.
    pub fn background_color(&self) -> Color {
        self.background
    }

    /// Returns the window title.
    pub fn title(&self) -> &str {
        &self.config.title
    }

    /// Chooses light, dark, or the operating-system theme. Defaults to the system.
    pub fn theme(mut self, theme: vide_core::ThemePreference) -> Self {
        self.theme = theme;
        self
    }

    /// Returns the theme preference.
    pub fn theme_preference(&self) -> vide_core::ThemePreference {
        self.theme
    }

    /// Chooses native, integrated or custom window decorations.
    pub fn decorations(mut self, decorations: vide_core::Decorations) -> Self {
        self.decorations = decorations;
        self.config.decorations = match decorations {
            vide_core::Decorations::Native => vide_platform::Decorations::Native,
            vide_core::Decorations::Integrated => vide_platform::Decorations::Integrated,
            vide_core::Decorations::Custom => vide_platform::Decorations::Custom,
        };
        self
    }

    /// Returns the decoration mode.
    pub fn decoration_mode(&self) -> vide_core::Decorations {
        self.decorations
    }

    /// Sets the drop shadow around an integrated or custom window. Pass
    /// `None` to turn it off.
    ///
    /// Defaults to [`WindowShadow::default`](vide_core::WindowShadow). The
    /// transparent margin that holds the shadow is part of the window
    /// [`size`](Self::size) and is sized to fit the shadow.
    ///
    /// Only Linux draws this shadow, and only when the surface supports
    /// transparency. Windows and macOS keep the system shadow.
    /// [`ChromeCapabilities::client_shadow`](vide_core::ChromeCapabilities::client_shadow)
    /// reports whether the platform supports it.
    ///
    /// ```
    /// use vide::prelude::*;
    ///
    /// let soft = WindowOptions::new("Notes")
    ///     .decorations(Decorations::Custom)
    ///     .shadow(WindowShadow::default().offset(6.0, 10.0).blur(20.0).opacity(0.4));
    /// let flat = WindowOptions::new("Flat")
    ///     .decorations(Decorations::Custom)
    ///     .shadow(None);
    /// assert!(soft.window_shadow().is_some());
    /// assert_eq!(flat.window_shadow(), None);
    /// ```
    pub fn shadow(mut self, shadow: impl Into<Option<vide_core::WindowShadow>>) -> Self {
        self.shadow = shadow.into().map(vide_core::WindowShadow::clamped);
        self
    }

    /// Returns the configured window shadow, or `None` when it is off.
    pub fn window_shadow(&self) -> Option<vide_core::WindowShadow> {
        self.shadow
    }

    fn validate(&self) -> Result<()> {
        let check = |what: &str, (w, h): (u32, u32)| {
            if (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h) {
                Ok(())
            } else {
                Err(Error::InvalidWindow(format!(
                    "{what} {w}x{h} for \"{}\" must have sides between 1 and {MAX_SIDE}",
                    self.config.title
                )))
            }
        };
        check("size", (self.config.width, self.config.height))?;
        if let Some(min) = self.config.min_size {
            check("minimum size", min)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_requires_a_window() {
        assert_eq!(App::new("empty").run(), Err(Error::NoWindows));
    }

    #[test]
    fn rejects_bad_sizes() {
        for options in [
            WindowOptions::new("a").size(0, 100),
            WindowOptions::new("b").size(100, MAX_SIDE + 1),
            WindowOptions::new("c").min_size(10, 0),
        ] {
            let result = App::new("bad").window(options, |_| crate::empty()).run();
            assert!(matches!(result, Err(Error::InvalidWindow(_))));
        }
    }

    #[test]
    fn rejects_invalid_fonts() {
        let app = App::new("fonts")
            .font(b"nope".to_vec())
            .window(WindowOptions::new("a"), |_| crate::empty());
        assert!(matches!(app.run(), Err(Error::Font(_))));
    }

    #[test]
    fn shadow_can_be_set_and_disabled() {
        use vide_core::WindowShadow;
        let options = WindowOptions::new("a");
        assert_eq!(options.window_shadow(), Some(WindowShadow::default()));
        let custom = WindowShadow::new(Color::rgb(10, 20, 30)).offset(2.0, 3.0);
        assert_eq!(options.clone().shadow(custom).window_shadow(), Some(custom));
        assert_eq!(options.shadow(None).window_shadow(), None);
    }

    #[test]
    fn background_is_opaque() {
        let options = WindowOptions::new("a").background(Color::rgba(255, 0, 0, 10));
        assert_eq!(options.background, Color::rgb(255, 0, 0));
    }
}
