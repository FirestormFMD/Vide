//! Design tokens, light and dark themes, and window breakpoints.

use std::time::Duration;

use vide_scene::Color;

/// How a window chooses between the light and dark themes.
///
/// ```
/// use vide_core::{Theme, ThemePreference};
///
/// assert_eq!(
///     Theme::resolve(ThemePreference::Light, None),
///     Theme::light()
/// );
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemePreference {
    /// Follow the operating system. Falls back to dark when unknown.
    #[default]
    System,
    /// Always use the light theme.
    Light,
    /// Always use the dark theme.
    Dark,
}

/// Which theme is currently active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorScheme {
    /// Light surfaces and dark text.
    Light,
    /// Dark surfaces and light text. This is the default.
    #[default]
    Dark,
}

/// Named colors used by the built-in widgets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// Window background.
    pub background: Color,
    /// Panels and cards.
    pub surface: Color,
    /// Controls resting on a surface.
    pub raised: Color,
    /// Hover fill for raised controls.
    pub raised_hover: Color,
    /// Pressed fill for raised controls.
    pub raised_press: Color,
    /// Subtle separators and borders.
    pub line: Color,
    /// Main text.
    pub text: Color,
    /// Secondary text.
    pub muted: Color,
    /// Accent fill.
    pub accent: Color,
    /// Accent fill while hovered.
    pub accent_hover: Color,
    /// Accent fill while pressed.
    pub accent_press: Color,
    /// Text drawn on top of the accent.
    pub on_accent: Color,
    /// Keyboard focus ring.
    pub focus: Color,
    /// Dimmed backdrop behind modal dialogs.
    pub scrim: Color,
    /// Selection highlight in text fields.
    pub selection: Color,
    /// Caret in text fields.
    pub caret: Color,
    /// Track of a slider or progress bar.
    pub track: Color,
}

/// Spacing scale in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// 4 px.
    pub xs: f32,
    /// 8 px.
    pub sm: f32,
    /// 12 px.
    pub md: f32,
    /// 16 px.
    pub lg: f32,
    /// 24 px.
    pub xl: f32,
}

/// Corner radii in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// Small controls.
    pub sm: f32,
    /// Buttons and fields.
    pub md: f32,
    /// Cards and dialogs.
    pub lg: f32,
}

/// Type scale in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    /// Captions and helper text.
    pub sm: f32,
    /// Body text.
    pub md: f32,
    /// Section titles.
    pub lg: f32,
    /// Page titles.
    pub xl: f32,
}

/// A complete theme: colors and the shared spacing, radius and type scales.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Light or dark.
    pub scheme: ColorScheme,
    /// Color tokens.
    pub colors: Colors,
    /// Spacing tokens.
    pub spacing: Spacing,
    /// Radius tokens.
    pub radii: Radii,
    /// Type tokens.
    pub type_scale: TypeScale,
    /// Default animation durations.
    pub motion: Motion,
}

/// Durations used by transitions and examples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    /// Short hover and press changes.
    pub fast: Duration,
    /// Typical fades and moves.
    pub normal: Duration,
    /// Larger layout shifts.
    pub slow: Duration,
}

const MOTION: Motion = Motion {
    fast: Duration::from_millis(120),
    normal: Duration::from_millis(180),
    slow: Duration::from_millis(280),
};

const SPACING: Spacing = Spacing {
    xs: 4.0,
    sm: 8.0,
    md: 12.0,
    lg: 16.0,
    xl: 24.0,
};

const RADII: Radii = Radii {
    sm: 6.0,
    md: 8.0,
    lg: 12.0,
};

const TYPE: TypeScale = TypeScale {
    sm: 12.0,
    md: 14.0,
    lg: 18.0,
    xl: 24.0,
};

impl Theme {
    /// The default dark theme. Its colors match [`palette`](crate::palette).
    pub const fn dark() -> Self {
        Self {
            scheme: ColorScheme::Dark,
            colors: Colors {
                background: Color::hex(0x12181C),
                surface: Color::hex(0x1A2228),
                raised: Color::hex(0x26313A),
                raised_hover: Color::hex(0x313E48),
                raised_press: Color::hex(0x1F2930),
                line: Color::rgba(255, 255, 255, 26),
                text: Color::hex(0xE8EEF2),
                muted: Color::hex(0x9AAAB5),
                accent: Color::hex(0x19C8BC),
                accent_hover: Color::hex(0x3AD8CD),
                accent_press: Color::hex(0x14A89E),
                on_accent: Color::hex(0x06201E),
                focus: Color::hex(0x7FE9E1),
                scrim: Color::rgba(0, 0, 0, 140),
                selection: Color::rgba(25, 200, 188, 70),
                caret: Color::hex(0xE8EEF2),
                track: Color::hex(0x2C3842),
            },
            spacing: SPACING,
            radii: RADII,
            type_scale: TYPE,
            motion: MOTION,
        }
    }

    /// The default light theme.
    pub const fn light() -> Self {
        Self {
            scheme: ColorScheme::Light,
            colors: Colors {
                background: Color::hex(0xF3F6F7),
                surface: Color::hex(0xFFFFFF),
                raised: Color::hex(0xE7EEEF),
                raised_hover: Color::hex(0xDCE6E8),
                raised_press: Color::hex(0xCFDADC),
                line: Color::rgba(16, 32, 38, 28),
                text: Color::hex(0x142026),
                muted: Color::hex(0x4E616A),
                accent: Color::hex(0x0C8F86),
                accent_hover: Color::hex(0x0A7C75),
                accent_press: Color::hex(0x086860),
                on_accent: Color::hex(0xFFFFFF),
                focus: Color::hex(0x0C8F86),
                scrim: Color::rgba(12, 22, 26, 110),
                selection: Color::rgba(12, 143, 134, 55),
                caret: Color::hex(0x142026),
                track: Color::hex(0xD5E0E3),
            },
            spacing: SPACING,
            radii: RADII,
            type_scale: TYPE,
            motion: MOTION,
        }
    }

    /// Returns the theme for `scheme`.
    pub const fn from_scheme(scheme: ColorScheme) -> Self {
        match scheme {
            ColorScheme::Light => Self::light(),
            ColorScheme::Dark => Self::dark(),
        }
    }

    /// Resolves a preference against the operating system scheme.
    pub fn resolve(preference: ThemePreference, system: Option<ColorScheme>) -> Self {
        let scheme = match preference {
            ThemePreference::Light => ColorScheme::Light,
            ThemePreference::Dark => ColorScheme::Dark,
            ThemePreference::System => system.unwrap_or(ColorScheme::Dark),
        };
        Self::from_scheme(scheme)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

/// Width class of a window or container.
///
/// The settings example uses this to switch from a stacked layout to a
/// sidebar once there is room.
///
/// ```
/// use vide_core::Breakpoint;
///
/// assert_eq!(Breakpoint::from_width(480.0), Breakpoint::Compact);
/// assert!(Breakpoint::from_width(720.0).is_wide());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Breakpoint {
    /// Narrower than 640 logical pixels.
    #[default]
    Compact,
    /// At least 640 and narrower than 960 logical pixels.
    Medium,
    /// 960 logical pixels or wider.
    Expanded,
}

impl Breakpoint {
    /// Width at which the medium layout begins.
    pub const MEDIUM: f32 = 640.0;
    /// Width at which the expanded layout begins.
    pub const EXPANDED: f32 = 960.0;

    /// Classifies a width in logical pixels.
    pub fn from_width(width: f32) -> Self {
        if width >= Self::EXPANDED {
            Self::Expanded
        } else if width >= Self::MEDIUM {
            Self::Medium
        } else {
            Self::Compact
        }
    }

    /// Returns `true` for [`Medium`](Self::Medium) and [`Expanded`](Self::Expanded).
    pub fn is_wide(self) -> bool {
        !matches!(self, Self::Compact)
    }
}

crate::value_types!(ThemePreference, ColorScheme, Breakpoint);
