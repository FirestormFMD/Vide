use vide_core::{
    Accessibility, Available, Element, IntoProp, Invalidate, MeasureCx, PaintCx, Role, Widget,
};
use vide_scene::{Point, Size};
use vide_text::{RichText, TextAlign, TextLayout, TextOptions, TextStyle};

#[derive(Clone, PartialEq)]
enum Content {
    Plain(String),
    Rich(RichText),
}

impl Content {
    fn as_str(&self) -> &str {
        match self {
            Self::Plain(s) => s,
            Self::Rich(r) => r.text(),
        }
    }
}

/// Lays out and caches one block of text.
pub(crate) struct TextBlock {
    content: Content,
    align: TextAlign,
    max_lines: Option<usize>,
    tabular_numbers: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    line_height: f32,
    key: Option<(TextStyle, f32)>,
    /// Unwrapped layout.
    natural: Option<TextLayout>,
    min_width: Option<f32>,
    /// Layouts wrapped at given widths.
    wrapped: Vec<(f32, TextLayout)>,
}

/// Slack that keeps rounding from wrapping text that fits exactly.
const SLACK: f32 = 0.05;

impl TextBlock {
    pub fn new(text: String) -> Self {
        Self {
            content: Content::Plain(text),
            align: TextAlign::Start,
            max_lines: None,
            tabular_numbers: false,
            italic: false,
            underline: false,
            strikethrough: false,
            line_height: 1.4,
            key: None,
            natural: None,
            min_width: None,
            wrapped: Vec::new(),
        }
    }

    pub fn single_line(text: String) -> Self {
        Self {
            max_lines: Some(1),
            align: TextAlign::Center,
            ..Self::new(text)
        }
    }

    pub fn as_str(&self) -> &str {
        self.content.as_str()
    }

    pub fn set_text(&mut self, text: String) {
        self.content = Content::Plain(text);
        self.reset();
    }

    fn reset(&mut self) {
        self.key = None;
        self.natural = None;
        self.min_width = None;
        self.wrapped.clear();
    }

    fn prepare(&mut self, mut style: TextStyle, scale: f32) {
        style.italic = self.italic;
        style.underline = self.underline;
        style.strikethrough = self.strikethrough;
        style.line_height = self.line_height;
        // Color is applied when drawing, so it does not invalidate layouts.
        style.color = vide_scene::Color::WHITE;
        if !self
            .key
            .as_ref()
            .is_some_and(|(k, s)| *s == scale && *k == style)
        {
            self.reset();
            self.key = Some((style, scale));
        }
    }

    fn build(
        &self,
        width: Option<f32>,
        align: TextAlign,
        lay: &mut dyn FnMut(Lay<'_>) -> TextLayout,
    ) -> TextLayout {
        let options = TextOptions {
            max_width: width,
            align,
            max_lines: self.max_lines,
            tabular_numbers: self.tabular_numbers,
        };
        match &self.content {
            Content::Plain(s) => {
                let style = &self.key.as_ref().expect("prepared").0;
                lay(Lay::Plain(s, style, &options))
            }
            Content::Rich(r) => lay(Lay::Rich(r, &options)),
        }
    }

    fn natural(&mut self, lay: &mut dyn FnMut(Lay<'_>) -> TextLayout) -> Size {
        if self.natural.is_none() {
            self.natural = Some(self.build(None, TextAlign::Start, lay));
        }
        self.natural
            .as_ref()
            .map_or(Size::default(), TextLayout::size)
    }

    fn wrapped(
        &mut self,
        width: f32,
        lay: &mut dyn FnMut(Lay<'_>) -> TextLayout,
    ) -> &mut TextLayout {
        let index = match self.wrapped.iter().position(|(w, _)| *w == width) {
            Some(i) => i,
            None => {
                let layout = self.build(Some(width + SLACK), self.align, lay);
                if self.wrapped.len() >= 4 {
                    self.wrapped.remove(0);
                }
                self.wrapped.push((width, layout));
                self.wrapped.len() - 1
            }
        };
        &mut self.wrapped[index].1
    }

    pub fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        self.prepare(cx.text_style(), cx.scale());
        let width = cx.width();
        let mut lay = |l: Lay<'_>| match l {
            Lay::Plain(s, st, o) => cx.layout_text(s, st, o),
            Lay::Rich(r, o) => cx.layout_rich(r, o),
        };
        let natural = self.natural(&mut lay);
        match width {
            Available::MaxContent => natural,
            Available::MinContent => {
                if self.max_lines == Some(1) {
                    return Size::new(0.0, natural.height);
                }
                let min = match self.min_width {
                    Some(w) => w,
                    None => {
                        let w = self
                            .build(Some(0.0), TextAlign::Start, &mut lay)
                            .size()
                            .width;
                        self.min_width = Some(w);
                        w
                    }
                };
                let h = self.wrapped(min, &mut lay).size().height;
                Size::new(min, h)
            }
            Available::Definite(w) => {
                if natural.width <= w + SLACK {
                    natural
                } else {
                    let s = self.wrapped(w, &mut lay).size();
                    Size::new(s.width.min(w), s.height)
                }
            }
        }
    }

    pub fn paint(&mut self, cx: &mut PaintCx<'_>, center_vertically: bool) {
        self.prepare(cx.text_style(), cx.scale());
        let area = cx.content();
        let color = cx.style().text_color;
        let plain = matches!(self.content, Content::Plain(_));
        let align = self.align;
        let natural = self.natural(&mut |l| paint_lay(cx, l));
        let fits = natural.width <= area.width + SLACK;
        let mut origin = area.origin();
        let layout = if fits
            && align == TextAlign::Start
            && !self.natural.as_ref().is_some_and(TextLayout::is_rtl)
        {
            self.natural.as_mut().expect("measured")
        } else {
            self.wrapped(area.width, &mut |l| paint_lay(cx, l))
        };
        if center_vertically {
            origin = Point::new(
                origin.x,
                origin.y + (area.height - layout.size().height) / 2.0,
            );
        }
        if plain {
            cx.draw_text_colored(layout, origin, color);
        } else {
            cx.draw_text(layout, origin);
        }
    }
}

enum Lay<'a> {
    Plain(&'a str, &'a TextStyle, &'a TextOptions),
    Rich(&'a RichText, &'a TextOptions),
}

fn paint_lay(cx: &mut PaintCx<'_>, l: Lay<'_>) -> TextLayout {
    match l {
        Lay::Plain(s, st, o) => cx.layout_text(s, st, o),
        Lay::Rich(r, o) => cx.layout_rich(r, o),
    }
}

/// A block of read-only text. Created by [`text`] or [`rich_text`].
///
/// Text wraps to the available width and inherits its color, size, weight
/// and family from its ancestors.
pub struct Text {
    block: TextBlock,
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Text").field(&self.block.as_str()).finish()
    }
}

/// Shows text, which may be fixed or bound to signals.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::text;
///
/// let mut ui = TestUi::new(|cx| {
///     let n = cx.signal(3);
///     column().child(text(move || format!("{} files", n.get())).font_size(18))
/// });
/// assert!(ui.exists("3 files"));
/// ```
pub fn text<M>(content: impl IntoProp<String, M>) -> Element<Text> {
    Element::new(Text {
        block: TextBlock::new(String::new()),
    })
    .bind(content.into_prop(), Invalidate::Layout, |t, v| {
        t.block.set_text(v);
    })
}

/// Shows text made of differently styled spans.
///
/// Each span carries its own complete style.
///
/// ```
/// use vide_widgets::rich_text;
/// use vide_text::{RichText, TextStyle};
///
/// let base = TextStyle::new();
/// let line = rich_text(RichText::new().span("Saved ", base.clone()).span("just now", base.bold()));
/// ```
pub fn rich_text<M>(content: impl IntoProp<RichText, M>) -> Element<Text> {
    Element::new(Text {
        block: TextBlock::new(String::new()),
    })
    .bind(content.into_prop(), Invalidate::Layout, |t, v| {
        t.block.content = Content::Rich(v);
        t.block.reset();
    })
}

impl Widget for Text {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        self.block.measure(cx)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.block.paint(cx, false);
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Label;
        info.label = self.block.as_str().to_owned();
    }
}

impl Text {
    /// Returns the text shown.
    pub fn content(&self) -> &str {
        self.block.as_str()
    }

    /// Replaces the text. Use through [`Handle::update`](vide_core::Handle::update).
    pub fn set_content(&mut self, text: impl Into<String>) {
        self.block.set_text(text.into());
    }
}

macro_rules! text_props {
    ($($(#[$m:meta])* $name:ident: $t:ty;)*) => {
        $(
            $(#[$m])*
            fn $name<M>(self, value: impl IntoProp<$t, M>) -> Self;
        )*
    };
}

/// Options for [`text`] elements.
pub trait TextExt: Sized {
    text_props! {
        /// Aligns lines within the text block. Defaults to [`TextAlign::Start`].
        text_align: TextAlign;
        /// Limits the number of lines, ending cut-off text with an ellipsis.
        max_lines: usize;
        /// Turns italics on or off.
        italic: bool;
        /// Turns underlining on or off.
        underline: bool;
        /// Turns strikethrough on or off.
        strikethrough: bool;
        /// Sets the line height as a multiple of the font size. Defaults to 1.4.
        line_height: f32;
        /// Gives every digit the same width, so numbers in a column line up.
        /// Defaults to `false`.
        tabular_numbers: bool;
    }

    /// Keeps the text on one line, ending it with an ellipsis if too long.
    fn truncate(self) -> Self {
        self.max_lines(1usize)
    }
}

macro_rules! impl_text_props {
    ($($name:ident: $t:ty => |$b:ident, $v:ident| $body:expr;)*) => {
        $(fn $name<M>(self, value: impl IntoProp<$t, M>) -> Self {
            self.bind(value.into_prop(), Invalidate::Layout, |t, $v| {
                let $b = &mut t.block;
                $body;
                $b.reset();
            })
        })*
    };
}

impl TextExt for Element<Text> {
    impl_text_props! {
        text_align: TextAlign => |b, v| b.align = v;
        max_lines: usize => |b, v| b.max_lines = Some(v.max(1));
        italic: bool => |b, v| b.italic = v;
        underline: bool => |b, v| b.underline = v;
        strikethrough: bool => |b, v| b.strikethrough = v;
        line_height: f32 => |b, v| b.line_height = v;
        tabular_numbers: bool => |b, v| b.tabular_numbers = v;
    }
}
