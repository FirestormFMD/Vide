//! Font loading, text layout and glyph caching for Vide.
//!
//! A [`TextSystem`] shapes text into a [`TextLayout`] and draws it into a
//! [`DisplayList`]. Glyphs are rasterized once per size and cached in an
//! atlas texture. The Inter font is bundled, so text looks the same on every
//! platform.
//!
//! ```
//! use vide_scene::{Color, DisplayList};
//! use vide_text::{TextOptions, TextStyle, TextSystem};
//!
//! let mut text = TextSystem::without_system_fonts();
//! let style = TextStyle::new().size(16.0).color(Color::WHITE);
//! let layout = text.layout("Hello, Vide", &style, &TextOptions::new(), 1.0);
//! assert!(layout.size().width > 0.0);
//!
//! let mut list = DisplayList::new(Color::BLACK);
//! text.draw(&layout, (10.0, 10.0), &mut list);
//! assert!(!list.commands().is_empty());
//! ```

#![forbid(unsafe_code)]

mod atlas;
mod editor;
mod raster;
mod style;

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamilyName, FontStyle, FontWeight, LayoutContext,
    LineHeight, OverflowWrap, PositionedLayoutItem, StyleProperty,
};
use vide_scene::{
    Color, DisplayList, GlyphQuad, GlyphRun, PixelRect, Point, Rect, Size, Texture, TextureFormat,
};

use atlas::Atlas;
pub use editor::TextEditor;
use raster::{Face, Rasterizer};
pub use style::{FontFamily, RichText, TextAlign, TextOptions, TextStyle};

/// The family name of the bundled font.
pub const BUNDLED_FONT: &str = "Inter";
static INTER: &[u8] = include_bytes!("../fonts/Inter-Variable.ttf");

/// Largest font size, in physical pixels, that is rasterized.
const MAX_PIXEL_SIZE: f32 = 400.0;
const SUBPIXEL_STEPS: f32 = 4.0;
const ATLAS_INITIAL: u32 = 512;
const ATLAS_MAX: u32 = 4096;
const ELLIPSIS: &str = "…";

/// Errors from loading fonts.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FontError {
    /// The font file could not be read.
    #[error("could not read font file {path}: {reason}")]
    Io {
        /// The path that failed.
        path: String,
        /// The operating system's explanation.
        reason: String,
    },
    /// The data holds no usable TrueType or OpenType font.
    #[error("the data contains no usable TrueType or OpenType font")]
    Invalid,
}

/// Measurements of one laid-out line, in logical pixels from the top left
/// of the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct LineInfo {
    /// Byte range of the source text on this line.
    pub range: Range<usize>,
    /// The box the line occupies.
    pub bounds: Rect,
    /// Vertical position of the baseline.
    pub baseline: f32,
}

struct Run {
    face: usize,
    color: Color,
    glyphs: Vec<(u32, f32, f32)>,
}

/// Shaped and positioned text, ready to measure and draw.
///
/// A layout is built for one scale factor by [`TextSystem::layout`]. Build a
/// new one when the scale changes.
pub struct TextLayout {
    owner: u64,
    scale: f32,
    size: Size,
    lines: Vec<LineInfo>,
    runs: Vec<Run>,
    decorations: Vec<(Rect, Color)>,
    truncated: bool,
    rtl: bool,
}

impl fmt::Debug for TextLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextLayout")
            .field("size", &self.size)
            .field("scale", &self.scale)
            .field("lines", &self.lines.len())
            .field("truncated", &self.truncated)
            .finish_non_exhaustive()
    }
}

impl TextLayout {
    /// Returns the size of the laid-out text in logical pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Returns the scale factor the layout was built for.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Returns the lines from top to bottom.
    pub fn lines(&self) -> &[LineInfo] {
        &self.lines
    }

    /// Returns the baseline of the first line, useful for aligning text
    /// with neighboring content.
    pub fn baseline(&self) -> Option<f32> {
        self.lines.first().map(|l| l.baseline)
    }

    /// Returns `true` if [`TextOptions::max_lines`] cut the text short.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Replaces the color of all text in this layout without reshaping it.
    pub fn set_color(&mut self, color: Color) {
        for run in &mut self.runs {
            run.color = color;
        }
        for (_, c) in &mut self.decorations {
            *c = color;
        }
    }

    /// Returns `true` if the dominant direction is right to left.
    pub fn is_rtl(&self) -> bool {
        self.rtl
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct FaceKey {
    font: u64,
    index: u32,
    size: u32,
    coords: Vec<i16>,
    skew: u32,
    embolden: bool,
}

#[derive(Clone)]
struct Cached {
    page: Texture,
    source: PixelRect,
    left: i32,
    top: i32,
}

/// Loads fonts, lays out text and caches rasterized glyphs.
///
/// Create one per application and reuse it. See the [crate docs](crate) for
/// an example.
pub struct TextSystem {
    id: u64,
    fonts: FontContext,
    layouts: LayoutContext<u32>,
    raster: Rasterizer,
    masks: Atlas,
    colors: Atlas,
    faces: Vec<Face>,
    face_ids: HashMap<FaceKey, usize>,
    glyphs: HashMap<(usize, u32, u8), Option<Cached>>,
    generation: u64,
}

impl fmt::Debug for TextSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextSystem")
            .field("cached_glyphs", &self.glyphs.len())
            .finish_non_exhaustive()
    }
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

fn sane(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

impl TextSystem {
    /// Creates a text system with the bundled font and the system's fonts.
    ///
    /// System fonts supply characters the bundled font lacks, such as CJK
    /// scripts and emoji.
    pub fn new() -> Self {
        Self::build(true)
    }

    /// Creates a text system with only the bundled font.
    ///
    /// Output does not depend on the machine, which suits screenshot tests.
    pub fn without_system_fonts() -> Self {
        Self::build(false)
    }

    fn build(system_fonts: bool) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts,
        });
        let ids: Vec<_> = collection
            .register_fonts(Blob::new(Arc::new(INTER)), None)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        // Keep generic families usable when the system offers nothing.
        for generic in [
            GenericFamily::SansSerif,
            GenericFamily::Serif,
            GenericFamily::Monospace,
            GenericFamily::SystemUi,
        ] {
            collection.append_generic_families(generic, ids.iter().copied());
        }
        Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layouts: LayoutContext::new(),
            raster: Rasterizer::new(),
            masks: Atlas::new(TextureFormat::Alpha8, ATLAS_INITIAL, ATLAS_MAX),
            colors: Atlas::new(TextureFormat::Rgba8, 256, 2048),
            faces: Vec::new(),
            face_ids: HashMap::new(),
            glyphs: HashMap::new(),
            generation: 0,
        }
    }

    /// Adds the fonts in a TrueType or OpenType file held in memory.
    ///
    /// Returns the family names found, for use with [`FontFamily::named`].
    /// Added fonts also serve as fallbacks for missing characters.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::Invalid`] if `data` holds no usable font.
    pub fn add_font(&mut self, data: impl Into<Vec<u8>>) -> Result<Vec<String>, FontError> {
        let collection = &mut self.fonts.collection;
        let added = collection.register_fonts(Blob::from(data.into()), None);
        let mut names = Vec::new();
        for (id, _) in added {
            collection.append_generic_families(GenericFamily::SansSerif, std::iter::once(id));
            if let Some(name) = collection.family_name(id)
                && !names.iter().any(|n| n == name)
            {
                names.push(name.to_owned());
            }
        }
        if names.is_empty() {
            Err(FontError::Invalid)
        } else {
            Ok(names)
        }
    }

    /// Adds the fonts in a file on disk. See [`add_font`](Self::add_font).
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or holds no usable font.
    pub fn add_font_file(&mut self, path: impl AsRef<Path>) -> Result<Vec<String>, FontError> {
        let path = path.as_ref();
        let data = std::fs::read(path).map_err(|e| FontError::Io {
            path: path.display().to_string(),
            reason: e.to_string(),
        })?;
        self.add_font(data)
    }

    /// Returns `true` if a font family with this name is available.
    pub fn has_family(&mut self, name: &str) -> bool {
        self.fonts.collection.family_id(name).is_some()
    }

    /// Lays out `text` in one style for a display with `scale` physical
    /// pixels per logical pixel.
    pub fn layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        options: &TextOptions,
        scale: f32,
    ) -> TextLayout {
        self.build_layout(text, &[(0..text.len(), style.clone())], options, scale)
    }

    /// Lays out text with several styles.
    pub fn layout_rich(
        &mut self,
        text: &RichText,
        options: &TextOptions,
        scale: f32,
    ) -> TextLayout {
        self.build_layout(&text.text, &text.spans, options, scale)
    }

    fn shape(
        &mut self,
        text: &str,
        spans: &[(Range<usize>, TextStyle)],
        options: &TextOptions,
        scale: f32,
    ) -> parley::Layout<u32> {
        let fallback = TextStyle::default();
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, scale, false);
        builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::BreakWord));
        if options.tabular_numbers {
            builder.push_default(StyleProperty::FontFeatures(parley::FontFeatures::Source(
                "\"tnum\" 1".into(),
            )));
        }
        let root = spans.first().map_or(&fallback, |(_, s)| s);
        for property in properties(root, 0, scale) {
            builder.push_default(property);
        }
        for (i, (range, style)) in spans.iter().enumerate().skip(1) {
            let range = range.start.min(text.len())..range.end.min(text.len());
            if range.is_empty() {
                continue;
            }
            for property in properties(style, i as u32, scale) {
                builder.push(property, range.clone());
            }
        }
        let mut layout = builder.build(text);
        let align = match options.align {
            TextAlign::Start => Alignment::Start,
            TextAlign::Center => Alignment::Center,
            TextAlign::End => Alignment::End,
            TextAlign::Left => Alignment::Left,
            TextAlign::Right => Alignment::Right,
            TextAlign::Justify => Alignment::Justify,
        };
        layout.set_alignment(align, AlignmentOptions::default());
        layout.break_all_lines(max_advance(options, scale));
        layout
    }

    fn build_layout(
        &mut self,
        text: &str,
        spans: &[(Range<usize>, TextStyle)],
        options: &TextOptions,
        scale: f32,
    ) -> TextLayout {
        let scale = sane(scale, 1.0, 0.25, 16.0);
        let mut layout = self.shape(text, spans, options, scale);
        let mut truncated = false;
        if let Some(limit) = options.max_lines {
            let limit = limit.max(1);
            let width = max_advance(options, scale);
            let overflows = |l: &parley::Layout<u32>| {
                l.len() > limit || width.is_some_and(|w| l.width() > w + 0.5)
            };
            if overflows(&layout) {
                truncated = true;
                layout = self.truncate(text, spans, options, scale, &layout, limit);
            }
        }

        let mut out = TextLayout {
            owner: self.id,
            scale,
            size: Size::new(layout.width() / scale, layout.height() / scale),
            lines: Vec::with_capacity(layout.len()),
            runs: Vec::new(),
            decorations: Vec::new(),
            truncated,
            rtl: layout.is_rtl(),
        };
        let color_of = |i: u32| {
            spans
                .get(i as usize)
                .map_or_else(|| TextStyle::default().color, |(_, s)| s.color)
        };
        for line in layout.lines() {
            let m = line.metrics();
            let range = line.text_range();
            out.lines.push(LineInfo {
                range: range.start.min(text.len())..range.end.min(text.len()),
                bounds: Rect::new(
                    m.offset / scale,
                    m.block_min_coord / scale,
                    (m.advance - m.hanging_advance).max(0.0) / scale,
                    (m.block_max_coord - m.block_min_coord) / scale,
                ),
                baseline: m.baseline / scale,
            });
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let shaped = run.run();
                let synthesis = shaped.synthesis();
                let face = self.face(Face {
                    font: shaped.font().clone(),
                    size: shaped.font_size(),
                    coords: shaped
                        .normalized_coords()
                        .iter()
                        .map(|c| c.to_bits())
                        .collect(),
                    skew: synthesis.skew().unwrap_or(0.0),
                    embolden: synthesis.embolden(),
                });
                let style = run.style();
                let metrics = shaped.font_metrics();
                for (decoration, offset, thickness) in [
                    (
                        &style.underline,
                        metrics.underline_offset,
                        metrics.underline_size,
                    ),
                    (
                        &style.strikethrough,
                        metrics.strikethrough_offset,
                        metrics.strikethrough_size,
                    ),
                ] {
                    if let Some(d) = decoration {
                        let thickness = d.size.unwrap_or(thickness).round().max(1.0);
                        let y = (run.baseline().round() - d.offset.unwrap_or(offset)).round();
                        out.decorations.push((
                            Rect::new(run.offset(), y, run.advance(), thickness),
                            color_of(d.brush),
                        ));
                    }
                }
                out.runs.push(Run {
                    face,
                    color: color_of(style.brush),
                    glyphs: run.positioned_glyphs().map(|g| (g.id, g.x, g.y)).collect(),
                });
            }
        }
        out
    }

    /// Finds the longest prefix that fits in `limit` lines with an ellipsis.
    fn truncate(
        &mut self,
        text: &str,
        spans: &[(Range<usize>, TextStyle)],
        options: &TextOptions,
        scale: f32,
        full: &parley::Layout<u32>,
        limit: usize,
    ) -> parley::Layout<u32> {
        let width = max_advance(options, scale);
        let line = full.get(limit.min(full.len()) - 1);
        let range = line.as_ref().map_or(0..0, |l| l.text_range());
        // Candidate cut points on cluster boundaries of the last line.
        let mut cuts: Vec<usize> = line
            .iter()
            .flat_map(|l| l.runs())
            .flat_map(|r| r.clusters().map(|c| c.text_range()))
            .filter(|r| r.start >= range.start && r.end <= range.end)
            .flat_map(|r| [r.start, r.end])
            .collect();
        cuts.push(range.start);
        cuts.sort_unstable();
        cuts.dedup();

        let attempt = |this: &mut Self, cut: usize| {
            let kept = text[..cut].trim_end();
            let candidate = format!("{kept}{ELLIPSIS}");
            let mut spans: Vec<_> = spans
                .iter()
                .filter(|(r, _)| r.start < kept.len().max(1))
                .cloned()
                .collect();
            if let Some((r, _)) = spans.last_mut() {
                r.end = candidate.len();
            }
            this.shape(&candidate, &spans, options, scale)
        };
        let fits = |l: &parley::Layout<u32>| {
            l.len() <= limit && width.is_none_or(|w| l.width() <= w + 0.5)
        };

        let mut best = attempt(self, cuts[0]);
        let (mut lo, mut hi) = (1, cuts.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            let candidate = attempt(self, cuts[mid]);
            if fits(&candidate) {
                best = candidate;
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        best
    }

    fn face(&mut self, face: Face) -> usize {
        let key = FaceKey {
            font: face.font.data.id(),
            index: face.font.index,
            size: face.size.to_bits(),
            coords: face.coords.clone(),
            skew: face.skew.to_bits(),
            embolden: face.embolden,
        };
        *self.face_ids.entry(key).or_insert_with(|| {
            self.faces.push(face);
            self.faces.len() - 1
        })
    }

    fn glyph(&mut self, face: usize, glyph: u32, step: u8) -> Option<Cached> {
        let key = (face, glyph, step);
        if let Some(hit) = self.glyphs.get(&key) {
            return hit.clone();
        }
        let offset = f32::from(step) / SUBPIXEL_STEPS;
        let cached = self
            .raster
            .rasterize(&self.faces[face], glyph, offset)
            .and_then(|b| {
                let atlas = if b.color {
                    &mut self.colors
                } else {
                    &mut self.masks
                };
                let before = atlas.texture().clone();
                let source = atlas.insert(b.width, b.height, &b.pixels)?;
                let page = atlas.texture().clone();
                if page != before {
                    self.generation += 1;
                    if page.size() == before.size() || page.size().width < before.size().width {
                        // The atlas started over; forget glyphs on the old page.
                        self.glyphs
                            .retain(|_, c| c.as_ref().is_none_or(|c| c.page != before));
                    } else {
                        for c in self.glyphs.values_mut().flatten() {
                            if c.page == before {
                                c.page = page.clone();
                            }
                        }
                    }
                }
                Some(Cached {
                    page,
                    source,
                    left: b.left,
                    top: b.top,
                })
            });
        self.glyphs.insert(key, cached.clone());
        cached
    }

    /// Draws `layout` with its top-left corner at `origin`, in logical pixels.
    ///
    /// The layout should have been built by this text system at the display
    /// list's scale. A layout from another text system is ignored.
    pub fn draw(&mut self, layout: &TextLayout, origin: impl Into<Point>, list: &mut DisplayList) {
        if layout.owner != self.id {
            tracing::warn!("ignoring a text layout from another TextSystem");
            return;
        }
        let origin = origin.into();
        if !origin.x.is_finite() || !origin.y.is_finite() {
            return;
        }
        let scale = layout.scale;
        let (ox, oy) = (origin.x * scale, origin.y * scale);

        for run in &layout.runs {
            let mut batch: Option<GlyphRun> = None;
            for &(id, x, y) in &run.glyphs {
                let steps = ((ox + x) * SUBPIXEL_STEPS).round() as i32;
                let per = SUBPIXEL_STEPS as i32;
                let (px, step) = (steps.div_euclid(per), steps.rem_euclid(per) as u8);
                let py = (oy + y).round() as i32;
                let Some(g) = self.glyph(run.face, id, step) else {
                    continue;
                };
                if batch.as_ref().is_some_and(|b| b.atlas != g.page) {
                    list.glyphs(batch.take().expect("checked above"));
                }
                batch
                    .get_or_insert_with(|| GlyphRun {
                        atlas: g.page.clone(),
                        color: run.color,
                        glyphs: Vec::with_capacity(run.glyphs.len()),
                    })
                    .glyphs
                    .push(GlyphQuad {
                        x: px.saturating_add(g.left),
                        y: py.saturating_add(g.top),
                        source: g.source,
                    });
            }
            if let Some(batch) = batch {
                list.glyphs(batch);
            }
        }
        let s = list.scale();
        for &(r, color) in &layout.decorations {
            let rect = Rect::new(
                (ox + r.x) / s,
                (oy + r.y).round() / s,
                r.width / s,
                r.height / s,
            );
            list.fill_rect(rect, color);
        }
    }

    /// Draws a shaped [`parley::Layout`] produced by a [`TextEditor`].
    pub(crate) fn draw_layout(
        &mut self,
        layout: &parley::Layout<u32>,
        origin: Point,
        color: Color,
        scale: f32,
        list: &mut DisplayList,
    ) {
        let (ox, oy) = (origin.x * scale, origin.y * scale);
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let shaped = run.run();
                let synthesis = shaped.synthesis();
                let face = self.face(Face {
                    font: shaped.font().clone(),
                    size: shaped.font_size(),
                    coords: shaped
                        .normalized_coords()
                        .iter()
                        .map(|c| c.to_bits())
                        .collect(),
                    skew: synthesis.skew().unwrap_or(0.0),
                    embolden: synthesis.embolden(),
                });
                let style = run.style();
                let metrics = shaped.font_metrics();
                let mut batch: Option<GlyphRun> = None;
                for g in run.positioned_glyphs() {
                    let steps = ((ox + g.x) * SUBPIXEL_STEPS).round() as i32;
                    let per = SUBPIXEL_STEPS as i32;
                    let (px, step) = (steps.div_euclid(per), steps.rem_euclid(per) as u8);
                    let py = (oy + g.y).round() as i32;
                    let Some(cached) = self.glyph(face, g.id, step) else {
                        continue;
                    };
                    if batch.as_ref().is_some_and(|b| b.atlas != cached.page) {
                        list.glyphs(batch.take().expect("checked above"));
                    }
                    batch
                        .get_or_insert_with(|| GlyphRun {
                            atlas: cached.page.clone(),
                            color,
                            glyphs: Vec::new(),
                        })
                        .glyphs
                        .push(GlyphQuad {
                            x: px.saturating_add(cached.left),
                            y: py.saturating_add(cached.top),
                            source: cached.source,
                        });
                }
                if let Some(batch) = batch {
                    list.glyphs(batch);
                }
                if style.underline.is_some() {
                    let y = (oy + run.baseline() - metrics.underline_offset).round();
                    list.fill_rect(
                        Rect::new(
                            (ox + run.offset()) / scale,
                            y / scale,
                            run.advance() / scale,
                            metrics.underline_size.max(1.0) / scale,
                        ),
                        color,
                    );
                }
            }
        }
    }

    pub(crate) fn refresh_editor(&mut self, editor: &mut parley::editing::PlainEditor<u32>) {
        editor.refresh_layout(&mut self.fonts, &mut self.layouts);
    }

    pub(crate) fn with_editor<R>(
        &mut self,
        editor: &mut parley::editing::PlainEditor<u32>,
        f: impl FnOnce(&mut parley::editing::PlainEditorDriver<'_, u32>) -> R,
    ) -> R {
        let mut driver = editor.driver(&mut self.fonts, &mut self.layouts);
        f(&mut driver)
    }

    /// Returns the number of glyphs held in the cache.
    pub fn cached_glyphs(&self) -> usize {
        self.glyphs.len()
    }

    /// Returns the current side length of the glyph atlas in pixels.
    pub fn atlas_size(&self) -> u32 {
        self.masks.texture().size().width
    }

    /// Returns a counter that changes whenever the glyph atlas is replaced.
    ///
    /// Display lists built before the change stay valid, but they keep an
    /// old atlas page alive. Rebuild long-lived lists when this changes.
    pub fn cache_generation(&self) -> u64 {
        self.generation
    }

    /// Empties the glyph cache. Display lists already built stay valid.
    pub fn clear_cache(&mut self) {
        self.generation += 1;
        self.glyphs.clear();
        self.masks.reset();
        self.colors.reset();
    }
}

fn max_advance(options: &TextOptions, scale: f32) -> Option<f32> {
    options
        .max_width
        .filter(|w| w.is_finite())
        .map(|w| (w * scale).clamp(0.0, 1.0e7))
}

pub(crate) fn properties(
    style: &TextStyle,
    index: u32,
    scale: f32,
) -> Vec<StyleProperty<'static, u32>> {
    let mut families = Vec::with_capacity(3);
    match &style.family {
        FontFamily::Default => {}
        FontFamily::SystemUi => families.push(FontFamilyName::Generic(GenericFamily::SystemUi)),
        FontFamily::SansSerif => families.push(FontFamilyName::Generic(GenericFamily::SansSerif)),
        FontFamily::Serif => families.push(FontFamilyName::Generic(GenericFamily::Serif)),
        FontFamily::Monospace => families.push(FontFamilyName::Generic(GenericFamily::Monospace)),
        FontFamily::Named(name) => families.push(FontFamilyName::Named(name.clone().into())),
    }
    families.push(FontFamilyName::named(BUNDLED_FONT));
    families.push(FontFamilyName::Generic(GenericFamily::SansSerif));

    let size = sane(style.font_size, 14.0, 1.0, MAX_PIXEL_SIZE / scale);
    vec![
        StyleProperty::FontFamily(parley::FontFamily::List(families.into())),
        StyleProperty::FontSize(size),
        StyleProperty::FontWeight(FontWeight::new(f32::from(style.weight.clamp(1, 1000)))),
        StyleProperty::FontStyle(if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        }),
        StyleProperty::LineHeight(LineHeight::FontSizeRelative(sane(
            style.line_height,
            1.4,
            0.5,
            10.0,
        ))),
        StyleProperty::LetterSpacing(sane(style.letter_spacing, 0.0, -100.0, 1000.0)),
        StyleProperty::Underline(style.underline),
        StyleProperty::Strikethrough(style.strikethrough),
        StyleProperty::Brush(index),
    ]
}

// Loads fontconfig at runtime, so building on Linux needs no fontconfig headers.
use fontique as _;
