//! Backend-neutral description of what Vide draws.
//!
//! This crate holds the types shared between the UI core and the renderer:
//! [`Color`], geometry such as [`Rect`], [`Brush`]es, [`Texture`]s and the
//! [`DisplayList`] that ties them together. It knows nothing about Vulkan or
//! windows.
//!
//! ```
//! use vide_scene::{Color, DisplayList, Quad, Rect, Shadow};
//!
//! let mut list = DisplayList::new(Color::hex(0x12181C));
//! let card = Rect::new(24.0, 24.0, 240.0, 120.0);
//! list.shadow(Shadow::new(card, Color::BLACK.with_alpha(0.4)).radius(12.0));
//! list.quad(Quad::new(card, Color::hex(0x1E272D)).radius(12.0));
//! assert_eq!(list.commands().len(), 2);
//! ```

#![forbid(unsafe_code)]

mod brush;
mod color;
mod geometry;
mod model;
mod texture;

pub use brush::{Brush, Gradient, GradientKind, GradientStop, MAX_GRADIENT_STOPS};
pub use color::{Color, ParseColorError};
pub use geometry::{Corners, PhysicalSize, PixelRect, Point, Rect, Size};
pub use model::{Camera, Lighting, Projection, SceneModel, ShadeMode, Vertex, ViewportDraw};
pub use texture::{
    MAX_TEXTURE_SIZE, Texture, TextureError, TextureFormat, TextureUpdate, WeakTexture,
};

/// A line drawn just inside the edge of a [`Quad`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// Thickness in logical pixels.
    pub width: f32,
    /// Color of the line.
    pub color: Color,
}

/// A filled rectangle with optional rounded corners and border.
///
/// ```
/// use vide_scene::{Color, Quad, Rect};
///
/// let button = Quad::new(Rect::new(0.0, 0.0, 120.0, 36.0), Color::hex(0x00B8B0))
///     .radius(8.0)
///     .border(1.0, Color::WHITE.with_alpha(0.2));
/// assert_eq!(button.corners.top_left, 8.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    /// Outer bounds, including the border.
    pub rect: Rect,
    /// Corner radii.
    pub corners: Corners,
    /// Fill, which extends under the border.
    pub fill: Brush,
    /// Optional border inside the bounds.
    pub border: Option<Border>,
}

impl Quad {
    /// Creates a square-cornered rectangle without a border.
    pub fn new(rect: Rect, fill: impl Into<Brush>) -> Self {
        Self {
            rect,
            corners: Corners::ZERO,
            fill: fill.into(),
            border: None,
        }
    }

    /// Rounds the corners.
    pub fn radius(mut self, corners: impl Into<Corners>) -> Self {
        self.corners = corners.into();
        self
    }

    /// Adds a border of `width` logical pixels inside the bounds.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border = Some(Border { width, color });
        self
    }
}

/// A soft drop shadow cast by a rounded rectangle.
///
/// Draw the shadow before the shape that casts it. The area under `rect`
/// itself is left clear, so a translucent shape does not show its own shadow.
///
/// ```
/// use vide_scene::{Color, Rect, Shadow};
///
/// let shadow = Shadow::new(Rect::new(0.0, 0.0, 100.0, 60.0), Color::BLACK.with_alpha(0.3))
///     .radius(10.0)
///     .offset(0.0, 6.0)
///     .blur(16.0);
/// assert_eq!(shadow.blur, 16.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Bounds of the shape casting the shadow.
    pub rect: Rect,
    /// Corner radii of the casting shape.
    pub corners: Corners,
    /// Shadow color.
    pub color: Color,
    /// How far the shadow is shifted from the shape.
    pub offset: Point,
    /// Blur radius in logical pixels, as in CSS `box-shadow`.
    pub blur: f32,
    /// How far the shadow grows beyond the shape on every side.
    pub spread: f32,
    /// When `true`, the shadow is drawn inside the shape, as in CSS `inset`.
    pub inset: bool,
}

impl Shadow {
    /// Creates a shadow shifted 4 pixels down with a 12 pixel blur.
    pub fn new(rect: Rect, color: Color) -> Self {
        Self {
            rect,
            corners: Corners::ZERO,
            color,
            offset: Point::new(0.0, 4.0),
            blur: 12.0,
            spread: 0.0,
            inset: false,
        }
    }

    /// A drop shadow with the default offset, blur and spread.
    pub fn drop(rect: Rect, color: Color) -> Self {
        Self::new(rect, color)
    }

    /// An outer glow: no offset, a wide blur and a little spread.
    pub fn glow(rect: Rect, color: Color) -> Self {
        Self::new(rect, color)
            .offset(0.0, 0.0)
            .blur(18.0)
            .spread(2.0)
    }

    /// An inner shadow, shifted slightly down.
    pub fn inner(rect: Rect, color: Color) -> Self {
        Self::new(rect, color).inset().offset(0.0, 2.0).blur(8.0)
    }

    /// An inner glow: inset, no offset, a wide blur.
    pub fn inner_glow(rect: Rect, color: Color) -> Self {
        Self::new(rect, color).inset().offset(0.0, 0.0).blur(14.0)
    }

    /// Sets the corner radii of the casting shape.
    pub fn radius(mut self, corners: impl Into<Corners>) -> Self {
        self.corners = corners.into();
        self
    }

    /// Sets how far the shadow is shifted.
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

    /// Draws the shadow inside the shape instead of behind it.
    pub fn inset(mut self) -> Self {
        self.inset = true;
        self
    }
}

/// A [`Texture`] drawn into a rectangle.
///
/// ```
/// use vide_scene::{ImageDraw, PhysicalSize, Rect, Texture};
///
/// let texture = Texture::from_rgba8(PhysicalSize::new(1, 1), &[255; 4]).unwrap();
/// let image = ImageDraw::new(&texture, Rect::new(0.0, 0.0, 64.0, 64.0))
///     .radius(32.0)
///     .opacity(0.8);
/// assert_eq!(image.opacity, 0.8);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct ImageDraw {
    /// The pixels to draw.
    pub texture: Texture,
    /// Where to draw them. The image is stretched to fill this rectangle.
    pub rect: Rect,
    /// The part of the texture to draw.
    pub source: PixelRect,
    /// Corner radii.
    pub corners: Corners,
    /// Opacity from `0.0` to `1.0`.
    pub opacity: f32,
    /// Multiplied with the sampled color. [`Color::WHITE`] leaves the image unchanged.
    pub tint: Color,
}

impl ImageDraw {
    /// Draws the whole texture into `rect`.
    pub fn new(texture: &Texture, rect: Rect) -> Self {
        Self {
            texture: texture.clone(),
            rect,
            source: texture.bounds(),
            corners: Corners::ZERO,
            opacity: 1.0,
            tint: Color::WHITE,
        }
    }

    /// Draws only part of the texture.
    pub fn source(mut self, source: PixelRect) -> Self {
        self.source = source;
        self
    }

    /// Rounds the corners.
    pub fn radius(mut self, corners: impl Into<Corners>) -> Self {
        self.corners = corners.into();
        self
    }

    /// Sets the opacity.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Multiplies the image by `tint`.
    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }
}

/// A video frame drawn from separate luma and chroma planes.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoDraw {
    /// Full-resolution luma, [`TextureFormat::R8`].
    pub luma: Texture,
    /// Half-resolution interleaved chroma, [`TextureFormat::Rg8`].
    pub chroma: Texture,
    /// Where to draw the frame. The image is stretched to fill this rectangle.
    pub rect: Rect,
    /// Corner radii.
    pub corners: Corners,
    /// Opacity from `0.0` to `1.0`.
    pub opacity: f32,
    /// `true` when luma uses the limited 16–235 range.
    pub limited_range: bool,
    /// `true` for BT.709, otherwise BT.601.
    pub bt709: bool,
}

impl VideoDraw {
    /// Draws a decoded frame into `rect`.
    pub fn new(luma: &Texture, chroma: &Texture, rect: Rect) -> Self {
        Self {
            luma: luma.clone(),
            chroma: chroma.clone(),
            rect,
            corners: Corners::ZERO,
            opacity: 1.0,
            limited_range: true,
            bt709: true,
        }
    }

    /// Rounds the corners.
    pub fn radius(mut self, corners: impl Into<Corners>) -> Self {
        self.corners = corners.into();
        self
    }

    /// Sets the opacity.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }
}

/// One glyph copied texel for pixel out of an atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphQuad {
    /// Left edge in physical pixels.
    pub x: i32,
    /// Top edge in physical pixels.
    pub y: i32,
    /// The glyph's texels in the atlas. The drawn size equals this size.
    pub source: PixelRect,
}

/// Glyphs from one atlas page drawn in one color.
///
/// Glyphs are positioned in physical pixels because they are rasterized for
/// one specific scale. Text layout produces these; applications rarely build
/// them by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    /// The atlas page. [`TextureFormat::Alpha8`] pages are tinted with
    /// `color`; [`TextureFormat::Rgba8`] pages keep their own colors and use
    /// only the alpha of `color`.
    pub atlas: Texture,
    /// Tint for coverage masks.
    pub color: Color,
    /// The glyphs.
    pub glyphs: Vec<GlyphQuad>,
}

/// A region that limits drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    /// Visible bounds.
    pub rect: Rect,
    /// Corner radii.
    pub corners: Corners,
}

/// An offscreen group used for opacity, content blur and backdrop blur.
///
/// Commands between [`DrawCommand::PushLayer`] and [`DrawCommand::PopLayer`]
/// are drawn together, then composited. [`opacity`](Self::opacity) fades the
/// group as a whole, so overlapping shapes do not show through each other.
///
/// ```
/// use vide_scene::{Layer, Rect};
///
/// let glass = Layer::new(Rect::new(16.0, 16.0, 240.0, 120.0))
///     .radius(12.0)
///     .backdrop_blur(20.0);
/// assert_eq!(glass.backdrop_blur, 20.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Bounds of the group. Backdrop blur is clipped to this rectangle.
    pub rect: Rect,
    /// Corner radii used when clipping backdrop blur.
    pub corners: Corners,
    /// Group opacity from `0.0` to `1.0`.
    pub opacity: f32,
    /// Blur radius of the group's own pixels, in logical pixels.
    pub blur: f32,
    /// Blur radius of the backdrop behind [`rect`](Self::rect), in logical pixels.
    pub backdrop_blur: f32,
}

impl Layer {
    /// Creates an opaque layer with no blur.
    pub fn new(rect: Rect) -> Self {
        Self {
            rect,
            corners: Corners::ZERO,
            opacity: 1.0,
            blur: 0.0,
            backdrop_blur: 0.0,
        }
    }

    /// Rounds the backdrop clip.
    pub fn radius(mut self, corners: impl Into<Corners>) -> Self {
        self.corners = corners.into();
        self
    }

    /// Sets group opacity.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Blurs the layer contents.
    pub fn blur(mut self, blur: f32) -> Self {
        self.blur = blur;
        self
    }

    /// Blurs the backdrop behind the layer.
    pub fn backdrop_blur(mut self, blur: f32) -> Self {
        self.backdrop_blur = blur;
        self
    }
}

/// One entry in a [`DisplayList`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DrawCommand {
    /// Draws a rectangle.
    Quad(Quad),
    /// Draws a shadow.
    Shadow(Shadow),
    /// Draws an image.
    Image(ImageDraw),
    /// Draws a YUV video frame.
    Video(VideoDraw),
    /// Renders a 3D viewport into a texture before the 2D pass.
    Viewport(ViewportDraw),
    /// Draws glyphs.
    Glyphs(GlyphRun),
    /// Restricts later commands to this region, within any enclosing clip.
    PushClip(Clip),
    /// Ends the most recent clip.
    PopClip,
    /// Starts an offscreen group.
    PushLayer(Layer),
    /// Ends the most recent group and composites it.
    PopLayer,
}

impl DrawCommand {
    /// Returns this command moved by `offset` logical pixels and faded by
    /// `opacity`.
    ///
    /// Glyphs move by whole physical pixels at `scale`. Fading applies to
    /// each command on its own, so overlapping shapes show through each other.
    pub fn transformed(&self, offset: Point, opacity: f32, scale: f32) -> Self {
        let fade = |c: Color| {
            if opacity < 1.0 {
                c.with_alpha(c.to_f32()[3] * opacity)
            } else {
                c
            }
        };
        let mut out = self.clone();
        match &mut out {
            Self::Quad(q) => {
                q.rect = q.rect.offset(offset.x, offset.y);
                if opacity < 1.0 {
                    q.fill = q.fill.faded(opacity);
                }
                if let Some(b) = &mut q.border {
                    b.color = fade(b.color);
                }
            }
            Self::Shadow(s) => {
                s.rect = s.rect.offset(offset.x, offset.y);
                s.color = fade(s.color);
            }
            Self::Image(i) => {
                i.rect = i.rect.offset(offset.x, offset.y);
                i.opacity *= opacity;
            }
            Self::Video(v) => {
                v.rect = v.rect.offset(offset.x, offset.y);
                v.opacity *= opacity;
            }
            Self::Viewport(_) => {}
            Self::Glyphs(run) => {
                run.color = fade(run.color);
                let (dx, dy) = (
                    (offset.x * scale).round() as i32,
                    (offset.y * scale).round() as i32,
                );
                for g in &mut run.glyphs {
                    g.x = g.x.saturating_add(dx);
                    g.y = g.y.saturating_add(dy);
                }
            }
            Self::PushClip(c) => c.rect = c.rect.offset(offset.x, offset.y),
            Self::PopClip => {}
            Self::PushLayer(layer) => {
                layer.rect = layer.rect.offset(offset.x, offset.y);
                layer.opacity *= opacity;
            }
            Self::PopLayer => {}
        }
        out
    }
}

/// An owned description of one frame's contents.
///
/// Commands are drawn in the order they were added, later ones on top.
/// Coordinates are in logical pixels and the renderer multiplies them by the
/// list's [`scale`](Self::scale). A display list is plain data with no ties
/// to a GPU or a window, so it can be built on one thread and rendered on
/// another.
///
/// ```
/// use vide_scene::{Color, DisplayList, Rect};
///
/// let mut list = DisplayList::new(Color::BLACK);
/// list.set_scale(2.0);
/// list.push_clip(Rect::new(0.0, 0.0, 100.0, 100.0), 8.0);
/// list.fill_rect(Rect::new(50.0, 50.0, 100.0, 100.0), Color::WHITE);
/// list.pop_clip();
/// assert_eq!(list.commands().len(), 3);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayList {
    background: Color,
    scale: f32,
    commands: Vec<DrawCommand>,
}

impl DisplayList {
    /// Creates an empty display list filled with `background`, at scale 1.
    pub const fn new(background: Color) -> Self {
        Self {
            background,
            scale: 1.0,
            commands: Vec::new(),
        }
    }

    /// Returns the color the frame is cleared to.
    pub const fn background(&self) -> Color {
        self.background
    }

    /// Replaces the color the frame is cleared to.
    pub fn set_background(&mut self, background: Color) {
        self.background = background;
    }

    /// Returns the number of physical pixels per logical pixel.
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    /// Sets the number of physical pixels per logical pixel.
    ///
    /// Values that are not finite and positive are ignored.
    pub fn set_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale;
        }
    }

    /// Returns the recorded commands in drawing order.
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    /// Removes every command, keeping the background and scale.
    pub fn clear(&mut self) {
        self.commands.clear();
    }

    /// Appends a command.
    pub fn push(&mut self, command: DrawCommand) {
        self.commands.push(command);
    }

    /// Fills a plain rectangle.
    pub fn fill_rect(&mut self, rect: Rect, fill: impl Into<Brush>) {
        self.quad(Quad::new(rect, fill));
    }

    /// Draws a [`Quad`].
    pub fn quad(&mut self, quad: Quad) {
        self.push(DrawCommand::Quad(quad));
    }

    /// Draws a [`Shadow`].
    pub fn shadow(&mut self, shadow: Shadow) {
        self.push(DrawCommand::Shadow(shadow));
    }

    /// Draws an image.
    pub fn image(&mut self, image: ImageDraw) {
        self.push(DrawCommand::Image(image));
    }

    /// Draws a video frame.
    pub fn video(&mut self, video: VideoDraw) {
        self.push(DrawCommand::Video(video));
    }

    /// Asks the renderer to refresh a 3D viewport texture.
    pub fn viewport(&mut self, viewport: ViewportDraw) {
        self.push(DrawCommand::Viewport(viewport));
    }

    /// Draws glyphs. Empty runs are dropped.
    pub fn glyphs(&mut self, run: GlyphRun) {
        if !run.glyphs.is_empty() {
            self.push(DrawCommand::Glyphs(run));
        }
    }

    /// Clips later commands to a rounded rectangle until [`pop_clip`](Self::pop_clip).
    pub fn push_clip(&mut self, rect: Rect, corners: impl Into<Corners>) {
        self.push(DrawCommand::PushClip(Clip {
            rect,
            corners: corners.into(),
        }));
    }

    /// Ends the most recent clip. Does nothing if no clip is active.
    pub fn pop_clip(&mut self) {
        self.push(DrawCommand::PopClip);
    }

    /// Starts a compositing group.
    pub fn push_layer(&mut self, layer: Layer) {
        self.push(DrawCommand::PushLayer(layer));
    }

    /// Ends the most recent compositing group.
    pub fn pop_layer(&mut self) {
        self.push(DrawCommand::PopLayer);
    }

    /// Visits every command, including those nested inside layers.
    pub fn for_each_command(&self, mut visit: impl FnMut(&DrawCommand)) {
        for command in &self.commands {
            visit(command);
        }
    }
}

impl Default for DisplayList {
    /// Creates a display list with an opaque black background.
    fn default() -> Self {
        Self::new(Color::BLACK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_list_is_sendable() {
        fn assert_send<T: Send + Sync + 'static>() {}
        assert_send::<DisplayList>();
    }

    #[test]
    fn ignores_invalid_scale() {
        let mut list = DisplayList::default();
        list.set_scale(1.5);
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            list.set_scale(bad);
        }
        assert_eq!(list.scale(), 1.5);
    }
}
