//! Window chrome state shared by the widget tree and the host.

use vide_scene::{Point, Size};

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
    /// Transparent margin used for a client-drawn shadow.
    pub shadow_margin: f32,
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
        }
    }
}

/// Width of the resize grab area, in logical pixels.
pub const RESIZE_BORDER: f32 = 6.0;

/// Returns the resize edge under `point`, if the window can be resized.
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
