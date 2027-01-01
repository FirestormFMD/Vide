//! Layout and appearance settings shared by every widget.

use vide_scene::{Brush, Color, Corners, Point, Shadow};
use vide_text::FontFamily;

use crate::IntoValue;
use crate::theme::{ControlLook, Theme};

/// Limits a user-supplied number to a sane range.
pub(crate) fn sane(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-100_000.0, 100_000.0)
    } else {
        0.0
    }
}

pub(crate) fn nonneg(v: f32) -> f32 {
    sane(v).max(0.0)
}

/// How wide or tall a widget should be.
///
/// A plain number means logical pixels: `.width(200)`.
///
/// ```
/// use vide_core::{Length, column, percent};
///
/// let panel = column().width(Length::Fill).height(percent(50.0)).max_width(600);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// Sized by its content and its parent.
    #[default]
    Auto,
    /// A fixed number of logical pixels.
    Px(f32),
    /// A percentage of the parent, from 0 to 100.
    Percent(f32),
    /// Takes the remaining space in the parent.
    Fill,
}

/// Shorthand for [`Length::Percent`]. `percent(50.0)` is half the parent.
pub fn percent(value: f32) -> Length {
    Length::Percent(value)
}

impl IntoValue<Length> for f32 {
    fn into_value(self) -> Length {
        Length::Px(self)
    }
}
impl IntoValue<Length> for i32 {
    fn into_value(self) -> Length {
        Length::Px(self as f32)
    }
}

/// A distance for each side of a box, used for padding and margin.
///
/// [`Insets`] is also the safe area a title bar leaves for system buttons.
///
/// A plain number applies to every side.
///
/// ```
/// use vide_core::Insets;
///
/// let padding = Insets::xy(16.0, 8.0);
/// assert_eq!((padding.left, padding.top), (16.0, 8.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// Top side.
    pub top: f32,
    /// Right side.
    pub right: f32,
    /// Bottom side.
    pub bottom: f32,
    /// Left side.
    pub left: f32,
}

impl Insets {
    /// Creates insets clockwise from the top.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// The same distance on every side.
    pub const fn all(v: f32) -> Self {
        Self::new(v, v, v, v)
    }

    /// `x` on the left and right, `y` on the top and bottom.
    pub const fn xy(x: f32, y: f32) -> Self {
        Self::new(y, x, y, x)
    }
}

impl IntoValue<Insets> for f32 {
    fn into_value(self) -> Insets {
        Insets::all(self)
    }
}
impl IntoValue<Insets> for i32 {
    fn into_value(self) -> Insets {
        Insets::all(self as f32)
    }
}

/// Where children sit across a container: horizontally in a column,
/// vertically in a row, and both ways in a grid or stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// At the left or top.
    Start,
    /// In the middle.
    Center,
    /// At the right or bottom.
    End,
    /// Stretched to fill the container.
    #[default]
    Stretch,
}

/// How children are spread along a row or column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Justify {
    /// Packed at the start.
    #[default]
    Start,
    /// Packed in the middle.
    Center,
    /// Packed at the end.
    End,
    /// First and last at the edges, equal space between.
    SpaceBetween,
    /// Equal space around each child.
    SpaceAround,
    /// Equal space everywhere, including the edges.
    SpaceEvenly,
}

/// The size of one column or row of a [`grid`](crate::grid).
///
/// ```
/// use vide_core::{Track, grid};
///
/// let page = grid().columns([Track::Px(200.0), Track::Fr(1.0)]);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// A fixed number of logical pixels.
    Px(f32),
    /// A percentage of the grid, from 0 to 100.
    Percent(f32),
    /// A share of the remaining space.
    Fr(f32),
    /// Sized by its content.
    Auto,
}

/// The pointer shape shown over a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Cursor {
    /// The usual arrow.
    #[default]
    Default,
    /// A pointing hand, for clickable things.
    Pointer,
    /// An I-beam, for text.
    Text,
    /// An open hand, for draggable things.
    Grab,
    /// A crosshair.
    Crosshair,
    /// Horizontal resizing.
    ResizeHorizontal,
    /// Vertical resizing.
    ResizeVertical,
}

crate::value_types!(Length, Insets, Align, Justify, Cursor);

impl<const N: usize> IntoValue<Vec<Track>> for [Track; N] {
    fn into_value(self) -> Vec<Track> {
        self.to_vec()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Flow {
    Row,
    Column,
    Grid,
    Stack,
}

/// Layout settings of one widget.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LayoutStyle {
    pub flow: Flow,
    pub width: Length,
    pub height: Length,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub padding: Insets,
    pub margin: Insets,
    pub gap: (f32, f32),
    pub align: Option<Align>,
    pub align_self: Option<Align>,
    pub justify: Justify,
    pub grow: f32,
    pub shrink: Option<f32>,
    pub wrap: bool,
    pub aspect_ratio: Option<f32>,
    pub columns: Vec<Track>,
    pub rows: Vec<Track>,
    pub auto_fill: Option<f32>,
    pub column_span: u16,
    pub row_span: u16,
    pub cell: Option<(u16, u16)>,
    pub absolute: Option<Point>,
    pub hidden: bool,
    pub fit: bool,
    /// Clip overflow and allow wheel scrolling.
    pub scroll: bool,
}

impl Default for LayoutStyle {
    fn default() -> Self {
        Self {
            flow: Flow::Column,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            padding: Insets::default(),
            margin: Insets::default(),
            gap: (0.0, 0.0),
            align: None,
            align_self: None,
            justify: Justify::Start,
            grow: 0.0,
            shrink: None,
            wrap: false,
            aspect_ratio: None,
            columns: Vec::new(),
            rows: Vec::new(),
            auto_fill: None,
            column_span: 1,
            row_span: 1,
            cell: None,
            absolute: None,
            hidden: false,
            fit: false,
            scroll: false,
        }
    }
}

/// The interaction state of a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WidgetState {
    /// The pointer is over this widget or one of its descendants.
    pub hovered: bool,
    /// The primary pointer button is held down on this widget.
    pub pressed: bool,
    /// This widget has keyboard focus.
    pub focused: bool,
    /// Focus arrived by keyboard, so a focus ring should be visible.
    pub focus_visible: bool,
    /// This widget or an ancestor is disabled.
    pub disabled: bool,
    /// This widget is the selected item in a group, such as a tab or radio.
    pub selected: bool,
}

/// The resolved appearance of a widget.
///
/// [`Widget::style`](crate::Widget::style) fills in defaults. Values set by
/// the application through builder methods override them afterwards.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// Fill behind the content.
    pub background: Brush,
    /// Border width in logical pixels. Borders are drawn inside the bounds
    /// and do not affect layout.
    pub border_width: f32,
    /// Border color.
    pub border_color: Color,
    /// Corner radii.
    pub corners: Corners,
    /// Optional drop shadow. Its rectangle and corners come from the widget.
    pub shadow: Option<Shadow>,
    /// Extra shadows, glows and inset effects drawn with [`shadow`](Self::shadow).
    pub effects: Vec<Shadow>,
    /// Classic 3D bevel drawn along the edges.
    pub bevel: Bevel,
    /// Specular highlight across the top of the widget.
    pub shine: Shine,
    /// Text color, inherited by descendants.
    pub text_color: Color,
    /// Font size, inherited by descendants.
    pub font_size: f32,
    /// Font weight, inherited by descendants.
    pub font_weight: u16,
    /// Font family, inherited by descendants.
    pub font_family: FontFamily,
    /// The active theme. Widgets read tokens from here.
    pub theme: Theme,
}

/// Colors of the default dark theme.
///
/// These constants stay available for examples and custom drawing. Built-in
/// widgets read the active [`Theme`] so they follow light and dark mode.
pub mod palette {
    use vide_scene::Color;

    /// Default window background.
    pub const BACKGROUND: Color = Color::hex(0x12181C);
    /// Panels and cards.
    pub const SURFACE: Color = Color::hex(0x1A2228);
    /// Controls resting on a surface.
    pub const RAISED: Color = Color::hex(0x26313A);
    /// Subtle separators and borders.
    pub const LINE: Color = Color::rgba(255, 255, 255, 26);
    /// Main text.
    pub const TEXT: Color = Color::hex(0xE8EEF2);
    /// Secondary text.
    pub const MUTED: Color = Color::hex(0x9AAAB5);
    /// The accent color, derived from the Vide logo.
    pub const ACCENT: Color = Color::hex(0x19C8BC);
    /// Text on top of [`ACCENT`].
    pub const ON_ACCENT: Color = Color::hex(0x06201E);
    /// Keyboard focus ring.
    pub const FOCUS: Color = Color::hex(0x7FE9E1);
}

impl Default for Style {
    fn default() -> Self {
        Self {
            background: Brush::Solid(Color::TRANSPARENT),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
            corners: Corners::ZERO,
            shadow: None,
            effects: Vec::new(),
            bevel: Bevel::None,
            shine: Shine::None,
            text_color: palette::TEXT,
            font_size: 14.0,
            font_weight: 400,
            font_family: FontFamily::Default,
            theme: Theme::dark(),
        }
    }
}

/// Appearance values set by the application.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StyleOverrides {
    pub background: Option<Brush>,
    pub hover_background: Option<Brush>,
    pub border: Option<(f32, Color)>,
    pub corners: Option<Corners>,
    pub shadow: Option<Shadow>,
    pub effects: Option<Vec<Shadow>>,
    pub bevel: Option<Bevel>,
    pub shine: Option<Shine>,
    pub text_color: Option<Color>,
    pub font_size: Option<f32>,
    pub font_weight: Option<u16>,
    pub font_family: Option<FontFamily>,
    pub opacity: f32,
    pub offset: Point,
    pub clip: bool,
}

impl Default for StyleOverrides {
    fn default() -> Self {
        Self {
            background: None,
            hover_background: None,
            border: None,
            corners: None,
            shadow: None,
            effects: None,
            bevel: None,
            shine: None,
            text_color: None,
            font_size: None,
            font_weight: None,
            font_family: None,
            opacity: 1.0,
            offset: Point::ZERO,
            clip: false,
        }
    }
}

impl StyleOverrides {
    pub fn apply(&self, style: &mut Style, state: WidgetState) {
        if let Some(b) = &self.background {
            style.background = b.clone();
        }
        if state.hovered
            && !state.disabled
            && let Some(b) = &self.hover_background
        {
            style.background = b.clone();
        }
        if let Some((w, c)) = self.border {
            style.border_width = w;
            style.border_color = c;
        }
        if let Some(c) = self.corners {
            style.corners = c;
        }
        if let Some(s) = self.shadow {
            style.shadow = Some(s);
        }
        if let Some(effects) = &self.effects {
            style.effects = effects.clone();
        }
        if let Some(bevel) = self.bevel {
            style.bevel = bevel;
        }
        if let Some(shine) = self.shine {
            style.shine = shine;
        }
        if let Some(c) = self.text_color {
            style.text_color = c;
        }
        if let Some(s) = self.font_size {
            style.font_size = s;
        }
        if let Some(w) = self.font_weight {
            style.font_weight = w;
        }
        if let Some(f) = &self.font_family {
            style.font_family = f.clone();
        }
    }
}

/// Raised or sunken 3D edges, as on classic Windows controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Bevel {
    /// No extra edges.
    #[default]
    None,
    /// Light on the top and left, dark on the bottom and right.
    Raised,
    /// Dark on the top and left, light on the bottom and right.
    Sunken,
}

/// A highlight band across the top of a control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shine {
    /// No highlight.
    #[default]
    None,
    /// A Windows 7 style glass highlight.
    Glass,
}

impl Style {
    /// Applies the theme's default chrome when the widget has not set its own.
    pub(crate) fn apply_theme_chrome(&mut self, look: ControlLook, filled: bool) {
        if !filled {
            return;
        }
        if self.bevel == Bevel::None {
            self.bevel = match look {
                ControlLook::Flat => Bevel::None,
                ControlLook::Bevel | ControlLook::Aero => Bevel::Raised,
            };
        }
        if self.shine == Shine::None && look == ControlLook::Aero {
            self.shine = Shine::Glass;
        }
    }
}

crate::value_types!(Bevel, Shine);
