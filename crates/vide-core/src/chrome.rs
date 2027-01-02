//! Window chrome state shared by the widget tree and the host.

use vide_scene::{Color, Point, Rect, Shadow, Size};

use crate::style::Insets;

/// How a window draws its title bar and border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Decorations {
    /// The operating system draws the title bar and border.
    #[default]
    Native,
    /// Content extends into the title bar. The system keeps its frame, and
    /// on macOS the traffic-light buttons.
    Integrated,
    /// The application draws the title bar, controls and border.
    Custom,
}

/// A window control an app can place in its own title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowControl {
    /// Minimize the window.
    Minimize,
    /// Maximize the window, or restore it when it is already maximized.
    Maximize,
    /// Close the window.
    Close,
}

/// An edge or corner used to resize an undecorated window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeEdge {
    /// Top edge.
    North,
    /// Bottom edge.
    South,
    /// Left edge.
    West,
    /// Right edge.
    East,
    /// Top-left corner.
    NorthWest,
    /// Top-right corner.
    NorthEast,
    /// Bottom-left corner.
    SouthWest,
    /// Bottom-right corner.
    SouthEast,
}

/// A request the widget tree makes of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    /// Start an interactive move.
    Drag,
    /// Start an interactive resize from `edge`.
    Resize(ResizeEdge),
    /// Minimize the window.
    Minimize,
    /// Maximize or restore the window.
    ToggleMaximize,
    /// Close the window.
    Close,
    /// Show the system window menu at this point, in logical pixels.
    ShowMenu(i32, i32),
}

/// What the current platform can do with window chrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeCapabilities {
    /// Integrated title bars are available.
    pub integrated: bool,
    /// Fully custom title bars and borders are available.
    pub custom: bool,
    /// The app draws the drop shadow in a transparent margin.
    pub client_shadow: bool,
    /// Hovering the maximize button can show a snap layout flyout.
    pub snap_layouts: bool,
    /// Window buttons sit on the left, as on macOS.
    pub controls_on_left: bool,
}

impl ChromeCapabilities {
    /// Capabilities for the platform this build targets.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self {
                integrated: true,
                custom: true,
                client_shadow: false,
                snap_layouts: false,
                controls_on_left: true,
            }
        } else if cfg!(windows) {
            Self {
                integrated: true,
                custom: true,
                client_shadow: false,
                snap_layouts: true,
                controls_on_left: false,
            }
        } else {
            Self {
                integrated: true,
                custom: true,
                client_shadow: true,
                snap_layouts: false,
                controls_on_left: false,
            }
        }
    }
}

/// The drop shadow Vide draws around an integrated or custom window on Linux.
///
/// Set it with `WindowOptions::shadow`. Vide sizes the transparent margin on
/// each side of the window so the whole shadow fits.
///
/// The default is a soft black shadow at 35% opacity, shifted 4 pixels right
/// and 8 pixels down, with a 16 pixel blur. It reads as light from the upper
/// left and needs at most 32 pixels of margin.
///
/// Windows and macOS draw their own window shadow and ignore this value.
/// [`ChromeCapabilities::client_shadow`] reports whether it applies.
///
/// ```
/// use vide_core::WindowShadow;
/// use vide_scene::Color;
///
/// let shadow = WindowShadow::new(Color::BLACK.with_alpha(0.4))
///     .offset(4.0, 8.0)
///     .blur(16.0);
/// assert_eq!(shadow.insets().bottom, 32.0);
/// assert_eq!(shadow.insets().top, 16.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowShadow {
    /// Shadow color. Its alpha sets the opacity.
    pub color: Color,
    /// How far the shadow is shifted, in logical pixels. Positive values move
    /// it right and down. Each axis is limited to
    /// [`MAX_EXTENT`](Self::MAX_EXTENT) in either direction.
    pub offset: Point,
    /// Blur radius in logical pixels, as in CSS `box-shadow`. Zero gives a
    /// hard edge. Limited to `0..=`[`MAX_EXTENT`](Self::MAX_EXTENT).
    pub blur: f32,
    /// How far the shadow grows on every side, in logical pixels. Negative
    /// values shrink it. Limited to [`MAX_EXTENT`](Self::MAX_EXTENT) in
    /// either direction.
    pub spread: f32,
}

impl Default for WindowShadow {
    fn default() -> Self {
        Self {
            color: Color::BLACK.with_alpha(0.35),
            offset: Point::new(4.0, 8.0),
            blur: 16.0,
            spread: 0.0,
        }
    }
}

fn bounded(v: f32, min: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(min, WindowShadow::MAX_EXTENT)
    }
}

impl WindowShadow {
    /// Largest magnitude accepted for offset, blur and spread, in logical pixels.
    pub const MAX_EXTENT: f32 = 64.0;

    /// Creates a shadow of `color` with the default offset, blur and spread.
    pub fn new(color: Color) -> Self {
        Self {
            color,
            ..Self::default()
        }
    }

    /// Sets the shadow color, including its opacity.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Replaces the opacity of the shadow color, from 0 to 1.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.color = self.color.with_alpha(opacity);
        self
    }

    /// Shifts the shadow right by `x` and down by `y`.
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = Point::new(x, y);
        self
    }

    /// Sets the blur radius. Zero gives a hard edge.
    pub fn blur(mut self, blur: f32) -> Self {
        self.blur = blur;
        self
    }

    /// Grows the shadow on every side. Negative values shrink it.
    pub fn spread(mut self, spread: f32) -> Self {
        self.spread = spread;
        self
    }

    /// Returns this shadow with every value inside its accepted range.
    pub fn clamped(self) -> Self {
        let min = -Self::MAX_EXTENT;
        Self {
            color: self.color,
            offset: Point::new(bounded(self.offset.x, min), bounded(self.offset.y, min)),
            blur: bounded(self.blur, 0.0),
            spread: bounded(self.spread, min),
        }
    }

    /// Space each side needs for the shadow to fade out fully, in whole
    /// logical pixels.
    ///
    /// The blur reaches 1.5 times its radius beyond the shifted shape. A
    /// fully transparent shadow needs no space.
    pub fn insets(self) -> Insets {
        if self.color.to_f32()[3] <= 0.0 {
            return Insets::default();
        }
        let s = self.clamped();
        // The renderer draws three standard deviations, each half the blur.
        let reach = s.blur * 1.5 + s.spread;
        let side = |shift: f32| (reach + shift).max(0.0).ceil();
        Insets::new(
            side(-s.offset.y),
            side(s.offset.x),
            side(s.offset.y),
            side(-s.offset.x),
        )
    }

    /// Converts this into a [`Shadow`] cast by `rect`.
    pub fn to_shadow(self, rect: Rect) -> Shadow {
        let s = self.clamped();
        Shadow::new(rect, s.color)
            .offset(s.offset.x, s.offset.y)
            .blur(s.blur)
            .spread(s.spread)
    }
}

/// Live window state that title bars read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowChrome {
    /// Decoration mode of this window.
    pub decorations: Decorations,
    /// The window has keyboard focus.
    pub focused: bool,
    /// The window is maximized.
    pub maximized: bool,
    /// The window is fullscreen.
    pub fullscreen: bool,
    /// Space reserved for system buttons, in logical pixels.
    pub safe_insets: Insets,
    /// Largest transparent margin used for a client-drawn shadow.
    ///
    /// [`shadow_insets`](Self::shadow_insets) gives the margin on each side.
    /// When [`shadow`](Self::shadow) is `None`, this margin applies to every
    /// side and the default shadow is drawn in it.
    pub shadow_margin: f32,
    /// The client-drawn shadow. Set it with [`with_shadow`](Self::with_shadow).
    pub shadow: Option<WindowShadow>,
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self {
            decorations: Decorations::Native,
            focused: true,
            maximized: false,
            fullscreen: false,
            safe_insets: Insets::default(),
            shadow_margin: 0.0,
            shadow: None,
        }
    }
}

impl WindowChrome {
    /// Sets the client-drawn shadow and the margin it needs. `None` removes both.
    pub fn with_shadow(mut self, shadow: Option<WindowShadow>) -> Self {
        self.shadow = shadow.map(WindowShadow::clamped);
        let i = self.shadow.map(WindowShadow::insets).unwrap_or_default();
        self.shadow_margin = i.top.max(i.right).max(i.bottom).max(i.left);
        self
    }

    /// Transparent margin on each side of the frame. Zero while maximized or
    /// fullscreen.
    pub fn shadow_insets(&self) -> Insets {
        if self.maximized || self.fullscreen {
            Insets::default()
        } else if let Some(shadow) = self.shadow {
            shadow.insets()
        } else {
            Insets::all(self.shadow_margin.max(0.0))
        }
    }

    /// The shadow currently drawn, if any.
    pub fn active_shadow(&self) -> Option<WindowShadow> {
        (self.shadow_insets() != Insets::default())
            .then(|| self.shadow.unwrap_or_default().clamped())
    }

    /// Bounds of the visible frame inside a surface of `size`.
    pub fn frame(&self, size: Size) -> Rect {
        let i = self.shadow_insets();
        Rect::new(
            i.left,
            i.top,
            (size.width - i.left - i.right).max(0.0),
            (size.height - i.top - i.bottom).max(0.0),
        )
    }

    /// Returns the resize edge under `point` on a surface of `size`.
    ///
    /// The grab area follows the visible frame. It reaches [`RESIZE_BORDER`]
    /// inside the frame and [`RESIZE_OUTSET`] into the shadow margin.
    /// Maximized and fullscreen windows have no resize edges.
    pub fn resize_edge(&self, size: Size, point: Point) -> Option<ResizeEdge> {
        let blocked = self.maximized || self.fullscreen;
        let i = self.shadow_insets();
        if i == Insets::default() {
            return resize_edge(size, point, blocked);
        }
        let frame = self.frame(size);
        let reach = |margin: f32| {
            if margin <= RESIZE_OUTSET {
                f32::INFINITY
            } else {
                RESIZE_OUTSET
            }
        };
        if point.x < frame.x - reach(i.left)
            || point.x > frame.right() + reach(i.right)
            || point.y < frame.y - reach(i.top)
            || point.y > frame.bottom() + reach(i.bottom)
        {
            return None;
        }
        resize_edge(
            frame.size(),
            Point::new(point.x - frame.x, point.y - frame.y),
            blocked,
        )
    }
}

/// How far the resize grab area extends into the shadow margin, in logical pixels.
pub const RESIZE_OUTSET: f32 = 10.0;

/// Width of the resize grab area, in logical pixels.
pub const RESIZE_BORDER: f32 = 6.0;

/// Returns the resize edge under `point`, if the window can be resized.
///
/// [`WindowChrome::resize_edge`] also accounts for a shadow margin.
pub fn resize_edge(size: Size, point: Point, maximized: bool) -> Option<ResizeEdge> {
    if maximized || size.width <= 0.0 || size.height <= 0.0 {
        return None;
    }
    let border = RESIZE_BORDER;
    let left = point.x <= border;
    let right = point.x >= size.width - border;
    let top = point.y <= border;
    let bottom = point.y >= size.height - border;
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => ResizeEdge::NorthWest,
        (_, true, true, _) => ResizeEdge::NorthEast,
        (true, _, _, true) => ResizeEdge::SouthWest,
        (_, true, _, true) => ResizeEdge::SouthEast,
        (true, _, _, _) => ResizeEdge::West,
        (_, true, _, _) => ResizeEdge::East,
        (_, _, true, _) => ResizeEdge::North,
        (_, _, _, true) => ResizeEdge::South,
        _ => return None,
    })
}

crate::value_types!(Decorations, WindowControl, ResizeEdge);
