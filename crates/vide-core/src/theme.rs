//! Design tokens, built-in themes, and window breakpoints.

use std::time::Duration;

use vide_scene::Color;

/// How a window chooses its theme.
///
/// ```
/// use vide_core::{Theme, ThemePreference};
///
/// assert_eq!(
///     Theme::resolve(ThemePreference::Light, None),
///     Theme::light()
/// );
/// assert_eq!(
///     Theme::resolve(ThemePreference::Oled, None),
///     Theme::oled()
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
    /// Always use the OLED theme, with a true-black background.
    Oled,
    /// Always use the Win 7 theme.
    Windows7,
    /// Always use the Win XP theme.
    WindowsXp,
    /// Always use the Pixel theme, with square corners.
    Pixel,
}

impl ThemePreference {
    /// The name shown in theme pickers.
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::Oled => "OLED",
            Self::Windows7 => "Win 7",
            Self::WindowsXp => "Win XP",
            Self::Pixel => "Pixel",
        }
    }

    /// Themes an app can offer besides following the system.
    pub const fn choices() -> [Self; 6] {
        [
            Self::Dark,
            Self::Light,
            Self::Oled,
            Self::Windows7,
            Self::WindowsXp,
            Self::Pixel,
        ]
    }
}

/// How built-in controls are shaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlLook {
    /// Flat fills, as in the default light and dark themes.
    #[default]
    Flat,
    /// Classic 3D bevel, as on Windows XP.
    Bevel,
    /// Classic bevel used by the Windows 7 theme.
    Aero,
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
    /// Accent for thin marks and indicators, such as sliders, progress bars,
    /// switches and focused field borders. `None`, the default in every
    /// built-in theme, uses [`accent`](Self::accent). Read it through
    /// [`indicator`](Self::indicator).
    pub line_accent: Option<Color>,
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

impl Colors {
    /// The accent for thin marks and indicators: [`line_accent`](Self::line_accent)
    /// when set, otherwise [`accent`](Self::accent).
    ///
    /// Filled buttons keep using `accent`. Custom widgets can use this for
    /// their own lines, outlines and small indicators.
    ///
    /// ```
    /// use vide_core::Theme;
    /// use vide_scene::Color;
    ///
    /// let mut colors = Theme::light().colors;
    /// colors.accent = Color::hex(0xFFCB00);
    /// assert_eq!(colors.indicator(), colors.accent);
    ///
    /// colors.line_accent = Some(Color::hex(0xA78401));
    /// assert_eq!(colors.indicator(), Color::hex(0xA78401));
    /// ```
    pub const fn indicator(&self) -> Color {
        match self.line_accent {
            Some(color) => color,
            None => self.accent,
        }
    }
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
    /// How filled controls are shaded.
    pub look: ControlLook,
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
                line_accent: None,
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
            look: ControlLook::Flat,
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
                line_accent: None,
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
            look: ControlLook::Flat,
        }
    }

    /// A dark theme with a true-black background, for OLED panels.
    pub const fn oled() -> Self {
        Self {
            scheme: ColorScheme::Dark,
            colors: Colors {
                background: Color::hex(0x000000),
                surface: Color::hex(0x0C0C0C),
                raised: Color::hex(0x1A1A1A),
                raised_hover: Color::hex(0x262626),
                raised_press: Color::hex(0x121212),
                line: Color::rgba(255, 255, 255, 36),
                text: Color::hex(0xF4F4F4),
                muted: Color::hex(0xB0B0B0),
                accent: Color::hex(0x19C8BC),
                line_accent: None,
                accent_hover: Color::hex(0x3AD8CD),
                accent_press: Color::hex(0x14A89E),
                on_accent: Color::hex(0x002220),
                focus: Color::hex(0x7FE9E1),
                scrim: Color::rgba(0, 0, 0, 180),
                selection: Color::rgba(25, 200, 188, 80),
                caret: Color::hex(0xF4F4F4),
                track: Color::hex(0x2A2A2A),
            },
            spacing: SPACING,
            radii: RADII,
            type_scale: TYPE,
            motion: MOTION,
            look: ControlLook::Flat,
        }
    }

    /// A light theme inspired by Windows 7, with a blue accent.
    pub const fn windows_7() -> Self {
        Self {
            scheme: ColorScheme::Light,
            colors: Colors {
                background: Color::hex(0xEAF2FB),
                surface: Color::hex(0xF7FBFF),
                raised: Color::hex(0xD6E6F5),
                raised_hover: Color::hex(0xC5DBF0),
                raised_press: Color::hex(0xB7D0EA),
                line: Color::rgba(30, 70, 110, 50),
                text: Color::hex(0x1B2836),
                muted: Color::hex(0x3E5570),
                accent: Color::hex(0x2B6CB0),
                line_accent: None,
                accent_hover: Color::hex(0x245C98),
                accent_press: Color::hex(0x1C4C80),
                on_accent: Color::hex(0xFFFFFF),
                focus: Color::hex(0x2B6CB0),
                scrim: Color::rgba(16, 32, 48, 120),
                selection: Color::rgba(43, 108, 176, 60),
                caret: Color::hex(0x1B2836),
                track: Color::hex(0xC5D5E6),
            },
            spacing: SPACING,
            radii: Radii {
                sm: 3.0,
                md: 4.0,
                lg: 6.0,
            },
            type_scale: TYPE,
            motion: MOTION,
            look: ControlLook::Aero,
        }
    }

    /// A light theme inspired by Windows XP, with the Luna blue accent.
    pub const fn windows_xp() -> Self {
        Self {
            scheme: ColorScheme::Light,
            colors: Colors {
                background: Color::hex(0xECE9D8),
                surface: Color::hex(0xFFFFFF),
                raised: Color::hex(0xD4D0C8),
                raised_hover: Color::hex(0xC8C4BA),
                raised_press: Color::hex(0xB8B4AA),
                line: Color::rgba(64, 64, 64, 70),
                text: Color::hex(0x1A1A1A),
                muted: Color::hex(0x3F3F3F),
                accent: Color::hex(0x0054E3),
                line_accent: None,
                accent_hover: Color::hex(0x0046C0),
                accent_press: Color::hex(0x003A9E),
                on_accent: Color::hex(0xFFFFFF),
                focus: Color::hex(0x0054E3),
                scrim: Color::rgba(20, 20, 20, 120),
                selection: Color::rgba(0, 84, 227, 55),
                caret: Color::hex(0x1A1A1A),
                track: Color::hex(0xC8C4B8),
            },
            spacing: SPACING,
            radii: Radii {
                sm: 2.0,
                md: 3.0,
                lg: 3.0,
            },
            type_scale: TYPE,
            motion: MOTION,
            look: ControlLook::Bevel,
        }
    }

    /// A high-contrast theme with square corners.
    pub const fn pixel() -> Self {
        Self {
            scheme: ColorScheme::Dark,
            colors: Colors {
                background: Color::hex(0x1A1C2C),
                surface: Color::hex(0x262B44),
                raised: Color::hex(0x3A4466),
                raised_hover: Color::hex(0x4A5680),
                raised_press: Color::hex(0x2E3554),
                line: Color::hex(0x8B9BB4),
                text: Color::hex(0xF4F4F4),
                muted: Color::hex(0xC5D0E0),
                accent: Color::hex(0x41A6F6),
                line_accent: None,
                accent_hover: Color::hex(0x73C2F8),
                accent_press: Color::hex(0x2B86D4),
                on_accent: Color::hex(0x081018),
                focus: Color::hex(0xFFCD75),
                scrim: Color::rgba(8, 10, 18, 180),
                selection: Color::rgba(65, 166, 246, 90),
                caret: Color::hex(0xF4F4F4),
                track: Color::hex(0x3A4466),
            },
            spacing: SPACING,
            radii: Radii {
                sm: 0.0,
                md: 0.0,
                lg: 0.0,
            },
            type_scale: TYPE,
            motion: MOTION,
            look: ControlLook::Bevel,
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
        match preference {
            ThemePreference::Light => Self::light(),
            ThemePreference::Dark => Self::dark(),
            ThemePreference::Oled => Self::oled(),
            ThemePreference::Windows7 => Self::windows_7(),
            ThemePreference::WindowsXp => Self::windows_xp(),
            ThemePreference::Pixel => Self::pixel(),
            ThemePreference::System => Self::from_scheme(system.unwrap_or(ColorScheme::Dark)),
        }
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

crate::value_types!(ThemePreference, ColorScheme, Breakpoint, ControlLook);
