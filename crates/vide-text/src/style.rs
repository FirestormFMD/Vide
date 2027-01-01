use vide_scene::Color;

/// Which font family to use for text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FontFamily {
    /// Inter, the UI font bundled with Vide. Looks the same everywhere.
    #[default]
    Default,
    /// The operating system's interface font.
    SystemUi,
    /// The system's sans-serif font.
    SansSerif,
    /// The system's serif font.
    Serif,
    /// The system's monospaced font.
    Monospace,
    /// A family by name, such as `"Georgia"`. Falls back to the default
    /// font when it is not available.
    Named(String),
}

impl FontFamily {
    /// Selects a family by name.
    pub fn named(name: impl Into<String>) -> Self {
        Self::Named(name.into())
    }
}

/// Horizontal alignment of lines within a text block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Left for left-to-right text, right for right-to-left text.
    #[default]
    Start,
    /// Centered.
    Center,
    /// Right for left-to-right text, left for right-to-left text.
    End,
    /// Always left.
    Left,
    /// Always right.
    Right,
    /// Stretched to fill the width, except for the last line.
    Justify,
}

/// How a run of text looks.
///
/// ```
/// use vide_scene::Color;
/// use vide_text::TextStyle;
///
/// let heading = TextStyle::new().size(24.0).weight(700).color(Color::WHITE);
/// assert_eq!(heading.font_size, 24.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Font family.
    pub family: FontFamily,
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Weight from 100 (thin) to 900 (black). 400 is regular.
    pub weight: u16,
    /// Whether to use italic or slanted text.
    pub italic: bool,
    /// Text color.
    pub color: Color,
    /// Line height as a multiple of the font size.
    pub line_height: f32,
    /// Extra space between letters in logical pixels.
    pub letter_spacing: f32,
    /// Whether to underline.
    pub underline: bool,
    /// Whether to strike through.
    pub strikethrough: bool,
}

impl Default for TextStyle {
    /// 14 pixel white Inter with a line height of 1.4.
    fn default() -> Self {
        Self {
            family: FontFamily::Default,
            font_size: 14.0,
            weight: 400,
            italic: false,
            color: Color::WHITE,
            line_height: 1.4,
            letter_spacing: 0.0,
            underline: false,
            strikethrough: false,
        }
    }
}

impl TextStyle {
    /// Creates the default style.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the font family.
    pub fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }

    /// Sets the font size in logical pixels.
    pub fn size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Sets the weight, from 100 to 900.
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the weight to 700.
    pub fn bold(self) -> Self {
        self.weight(700)
    }

    /// Turns italics on or off.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// Sets the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets the line height as a multiple of the font size.
    pub fn line_height(mut self, multiple: f32) -> Self {
        self.line_height = multiple;
        self
    }

    /// Sets extra spacing between letters in logical pixels.
    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = spacing;
        self
    }

    /// Turns underlining on or off.
    pub fn underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    /// Turns strikethrough on or off.
    pub fn strikethrough(mut self, strikethrough: bool) -> Self {
        self.strikethrough = strikethrough;
        self
    }
}

/// Text made of differently styled spans.
///
/// ```
/// use vide_text::{RichText, TextStyle};
///
/// let base = TextStyle::new();
/// let text = RichText::new()
///     .span("Status: ", base.clone())
///     .span("ready", base.bold());
/// assert_eq!(text.text(), "Status: ready");
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    pub(crate) text: String,
    pub(crate) spans: Vec<(std::ops::Range<usize>, TextStyle)>,
}

impl RichText {
    /// Creates empty rich text.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `text` in `style`.
    pub fn span(mut self, text: &str, style: TextStyle) -> Self {
        let start = self.text.len();
        self.text.push_str(text);
        self.spans.push((start..self.text.len(), style));
        self
    }

    /// Returns the combined plain text.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Options for laying out a block of text.
///
/// ```
/// use vide_text::{TextAlign, TextOptions};
///
/// let options = TextOptions::new().max_width(240.0).align(TextAlign::Center).max_lines(2);
/// assert_eq!(options.max_width, Some(240.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextOptions {
    /// Width in logical pixels at which lines wrap. `None` disables wrapping.
    pub max_width: Option<f32>,
    /// Alignment within `max_width`, or within the widest line.
    pub align: TextAlign,
    /// Most lines to show. Overflowing text ends with an ellipsis.
    pub max_lines: Option<usize>,
    /// Whether digits all take the same width, so columns of numbers line up.
    pub tabular_numbers: bool,
}

impl TextOptions {
    /// Creates options with no wrapping, start alignment and no line limit.
    pub fn new() -> Self {
        Self::default()
    }

    /// Wraps lines at `width` logical pixels.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Sets the alignment.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Limits the number of lines and ends truncated text with `…`.
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = Some(lines);
        self
    }

    /// Turns equal-width digits on or off. Fonts without them keep their
    /// usual digits. Defaults to `false`.
    pub fn tabular_numbers(mut self, on: bool) -> Self {
        self.tabular_numbers = on;
        self
    }
}
