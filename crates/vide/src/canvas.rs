use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use vide_scene::{
    Brush, Color, Corners, DisplayList, ImageDraw, PhysicalSize, Point, Quad, Rect, Shadow, Size,
    Texture,
};
use vide_text::{RichText, TextLayout, TextOptions, TextStyle, TextSystem};

/// A drawing surface for one window, measured in logical pixels.
///
/// [`App::canvas_window`](crate::App::canvas_window) hands a canvas to your
/// drawing function. Shapes are drawn in call order, later ones on top, and
/// edges are snapped to physical pixels so they stay sharp at any scale.
///
/// This is a low-level interface for static content. For interactive
/// interfaces use [`App::window`](crate::App::window), and implement
/// [`Widget`](crate::Widget) to draw inside one.
///
/// ```
/// use vide::prelude::*;
///
/// let mut canvas = Canvas::new(320.0, 200.0);
/// let card = Rect::new(20.0, 20.0, 280.0, 100.0);
/// canvas.quad(Quad::new(card, Color::hex(0x1E272D)).radius(12.0));
/// let size = canvas.text("Hello", (36.0, 36.0), &TextStyle::new().size(20.0));
/// assert!(size.width > 0.0);
/// ```
pub struct Canvas {
    list: DisplayList,
    size: Size,
    text: Rc<RefCell<TextSystem>>,
}

impl fmt::Debug for Canvas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Canvas")
            .field("size", &self.size)
            .field("scale", &self.list.scale())
            .field("commands", &self.list.commands().len())
            .finish()
    }
}

impl Canvas {
    /// Creates an offscreen canvas at scale 1 that uses only the bundled font.
    ///
    /// Useful for measuring text or testing drawing code without a window.
    pub fn new(width: f32, height: f32) -> Self {
        let text = Rc::new(RefCell::new(TextSystem::without_system_fonts()));
        Self::with_text(
            Size::new(width, height),
            1.0,
            crate::WindowOptions::DEFAULT_BACKGROUND,
            text,
        )
    }

    pub(crate) fn with_text(
        size: Size,
        scale: f32,
        background: Color,
        text: Rc<RefCell<TextSystem>>,
    ) -> Self {
        let mut list = DisplayList::new(background);
        list.set_scale(scale);
        Self { list, size, text }
    }

    pub(crate) fn for_pixels(
        pixels: PhysicalSize,
        scale: f32,
        background: Color,
        text: Rc<RefCell<TextSystem>>,
    ) -> Self {
        Self::with_text(Size::from_physical(pixels, scale), scale, background, text)
    }

    pub(crate) fn into_list(self) -> DisplayList {
        self.list
    }

    /// Returns the drawable size in logical pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Returns the rectangle covering the whole canvas.
    pub fn bounds(&self) -> Rect {
        Rect::from_origin_size(Point::ZERO, self.size)
    }

    /// Returns the number of physical pixels per logical pixel.
    pub fn scale(&self) -> f32 {
        self.list.scale()
    }

    /// Replaces the background color for this drawing.
    pub fn set_background(&mut self, color: Color) {
        self.list.set_background(color.with_alpha(1.0));
    }

    /// Fills a plain rectangle with a color or gradient.
    pub fn fill_rect(&mut self, rect: Rect, fill: impl Into<Brush>) {
        self.list.fill_rect(rect, fill);
    }

    /// Draws a rectangle with rounded corners or a border.
    pub fn quad(&mut self, quad: Quad) {
        self.list.quad(quad);
    }

    /// Draws a soft shadow. Call this before drawing the shape that casts it.
    pub fn shadow(&mut self, shadow: Shadow) {
        self.list.shadow(shadow);
    }

    /// Draws an outer glow around `rect`. Call this before the shape.
    pub fn glow(&mut self, rect: Rect, color: Color, corners: impl Into<Corners>) {
        self.list.shadow(Shadow::glow(rect, color).radius(corners));
    }

    /// Draws an inner shadow clipped to `rect`. Call this after the fill.
    pub fn inner_shadow(&mut self, rect: Rect, color: Color, corners: impl Into<Corners>) {
        self.list.shadow(Shadow::inner(rect, color).radius(corners));
    }

    /// Draws an inner glow clipped to `rect`. Call this after the fill.
    pub fn inner_glow(&mut self, rect: Rect, color: Color, corners: impl Into<Corners>) {
        self.list
            .shadow(Shadow::inner_glow(rect, color).radius(corners));
    }

    /// Draws `texture` stretched to fill `rect`.
    pub fn image(&mut self, texture: &Texture, rect: Rect) {
        self.list.image(ImageDraw::new(texture, rect));
    }

    /// Draws an image with cropping, rounded corners or opacity.
    pub fn image_with(&mut self, image: ImageDraw) {
        self.list.image(image);
    }

    /// Runs `draw` with its output clipped to a rounded rectangle.
    ///
    /// Clips nest: an inner clip is limited by the outer one.
    pub fn clip(&mut self, rect: Rect, corners: impl Into<Corners>, draw: impl FnOnce(&mut Self)) {
        self.list.push_clip(rect, corners);
        draw(self);
        self.list.pop_clip();
    }

    /// Draws unwrapped text with its top-left corner at `origin`.
    ///
    /// Returns the size of the drawn text.
    pub fn text(&mut self, text: &str, origin: impl Into<Point>, style: &TextStyle) -> Size {
        self.text_with(text, origin, style, &TextOptions::new())
    }

    /// Draws text with wrapping, alignment or truncation.
    ///
    /// Returns the size of the drawn text.
    pub fn text_with(
        &mut self,
        text: &str,
        origin: impl Into<Point>,
        style: &TextStyle,
        options: &TextOptions,
    ) -> Size {
        let layout = self.layout(text, style, options);
        self.draw_layout(&layout, origin);
        layout.size()
    }

    /// Draws text made of several styled spans.
    ///
    /// Returns the size of the drawn text.
    pub fn rich_text(
        &mut self,
        text: &RichText,
        origin: impl Into<Point>,
        options: &TextOptions,
    ) -> Size {
        let layout = self
            .text
            .borrow_mut()
            .layout_rich(text, options, self.scale());
        self.draw_layout(&layout, origin);
        layout.size()
    }

    /// Draws one line of text centered in `rect`.
    pub fn text_centered(&mut self, text: &str, rect: Rect, style: &TextStyle) {
        let layout = self.layout(text, style, &TextOptions::new());
        let (c, s) = (rect.center(), layout.size());
        self.draw_layout(&layout, (c.x - s.width / 2.0, c.y - s.height / 2.0));
    }

    /// Measures text without drawing it.
    pub fn measure(&mut self, text: &str, style: &TextStyle, options: &TextOptions) -> Size {
        self.layout(text, style, options).size()
    }

    /// Lays out text for later drawing with [`draw_layout`](Self::draw_layout).
    pub fn layout(&mut self, text: &str, style: &TextStyle, options: &TextOptions) -> TextLayout {
        self.text
            .borrow_mut()
            .layout(text, style, options, self.scale())
    }

    /// Draws a layout made by [`layout`](Self::layout) at the same scale.
    pub fn draw_layout(&mut self, layout: &TextLayout, origin: impl Into<Point>) {
        self.text.borrow_mut().draw(layout, origin, &mut self.list);
    }
}

type DrawFn = dyn FnMut(&mut Canvas);

/// A drawing function attached to a window.
#[derive(Clone)]
pub(crate) struct Painter(pub Rc<RefCell<DrawFn>>);

impl Painter {
    pub fn paint(&self, mut canvas: Canvas) -> DisplayList {
        (self.0.borrow_mut())(&mut canvas);
        canvas.into_list()
    }
}

impl fmt::Debug for Painter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Painter")
    }
}
