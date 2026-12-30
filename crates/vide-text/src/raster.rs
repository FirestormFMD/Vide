//! Rasterizes single glyphs on the CPU.

use parley::FontData;
use skrifa::bitmap::BitmapData;
use skrifa::instance::{LocationRef, NormalizedCoord, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, Diagonal2};
use vello_cpu::{Level, Pixmap, RenderContext, RenderSettings, ResetOptions, Resources};

/// Everything about a font instance that affects a glyph's appearance.
#[derive(Clone)]
pub(crate) struct Face {
    pub font: FontData,
    /// Physical pixels per em.
    pub size: f32,
    pub coords: Vec<i16>,
    /// Synthetic slant in degrees.
    pub skew: f32,
    pub embolden: bool,
}

/// A rasterized glyph, tightly cropped.
pub(crate) struct Bitmap {
    /// Offset of the left edge from the pen position.
    pub left: i32,
    /// Offset of the top edge from the baseline, downward.
    pub top: i32,
    pub width: u32,
    pub height: u32,
    /// Coverage bytes, or premultiplied RGBA when `color` is set.
    pub pixels: Vec<u8>,
    pub color: bool,
}

pub(crate) struct Rasterizer {
    context: RenderContext,
    resources: Resources,
    pixmap: Pixmap,
}

/// Largest side of one glyph bitmap.
pub(crate) const MAX_GLYPH: u32 = 1024;

impl Rasterizer {
    pub fn new() -> Self {
        let settings = RenderSettings {
            // The portable path keeps glyph coverage identical across CPUs.
            level: Level::baseline(),
            num_threads: 0,
        };
        Self {
            context: RenderContext::new_with(64, 64, settings),
            resources: Resources::new(),
            pixmap: Pixmap::new(64, 64),
        }
    }

    /// Rasterizes `glyph` shifted right by `subpixel` pixels.
    ///
    /// Returns `None` for empty or unrenderable glyphs.
    pub fn rasterize(&mut self, face: &Face, glyph: u32, subpixel: f32) -> Option<Bitmap> {
        let font = FontRef::from_index(face.font.data.data(), face.font.index).ok()?;
        let id = GlyphId::new(glyph);
        let size = Size::new(face.size);
        let coords: Vec<NormalizedCoord> = face
            .coords
            .iter()
            .map(|&c| NormalizedCoord::from_bits(c))
            .collect();
        let location = LocationRef::new(&coords);

        // Bounds in font orientation: y grows upward.
        let s = face.size;
        let generous = (-0.5 * s, -0.75 * s, 2.0 * s, 1.5 * s);
        let (color, (x0, y0, x1, y1)) = if let Some(c) = font.color_glyphs().get(id) {
            let b = c
                .bounding_box(location, size)
                .map_or(generous, |b| (b.x_min, b.y_min, b.x_max, b.y_max));
            (true, b)
        } else if font
            .bitmap_strikes()
            .glyph_for_size(size, id)
            .is_some_and(|b| !matches!(b.data, BitmapData::Mask(_)))
        {
            (true, generous)
        } else {
            let b = font.glyph_metrics(size, location).bounds(id)?;
            if b.x_max <= b.x_min || b.y_max <= b.y_min {
                return None;
            }
            (false, (b.x_min, b.y_min, b.x_max, b.y_max))
        };

        let slant = face.skew.to_radians().tan();
        let embolden = if face.embolden && !color {
            s / 40.0
        } else {
            0.0
        };
        let margin = 2.0 + embolden.ceil();
        let lean = (slant * y0).abs().max((slant * y1).abs());
        let left = (x0 - lean - margin).floor();
        let right = (x1 + lean + margin + subpixel).ceil();
        let top = (-y1 - margin).floor();
        let bottom = (-y0 + margin).ceil();
        let (w, h) = (right - left, bottom - top);
        if !(w >= 1.0 && h >= 1.0 && w <= MAX_GLYPH as f32 && h <= MAX_GLYPH as f32) {
            return None;
        }
        let (w, h) = (w as u16, h as u16);

        self.context.reset_with(ResetOptions {
            size: Some((w, h)),
            shrink: false,
        });
        self.pixmap.resize(w, h);
        self.context.set_paint(AlphaColor::<Srgb>::WHITE);
        let mut run = self
            .context
            .glyph_run(&mut self.resources, &face.font)
            .font_size(s)
            .hint(!color)
            .normalized_coords(&face.coords);
        if slant != 0.0 {
            // The glyph transform applies after the flip to y-down.
            run = run.glyph_transform(Affine::skew(-f64::from(slant), 0.0));
        }
        if embolden > 0.0 {
            let e = f64::from(embolden);
            run = run.font_embolden(glifo::FontEmbolden::new(Diagonal2::new(e, e)));
        }
        let placed = vello_cpu::Glyph {
            id: glyph,
            x: subpixel - left,
            y: -top,
        };
        if let Err(e) = run.fill_glyphs(std::iter::once(placed)) {
            tracing::debug!("could not rasterize glyph {glyph}: {e:?}");
            return None;
        }
        self.context.flush();
        self.context.render(&mut self.pixmap, &mut self.resources);
        crop(
            self.pixmap.data_as_u8_slice(),
            usize::from(w),
            usize::from(h),
            (left as i32, top as i32),
            color,
        )
    }
}

fn crop(rgba: &[u8], w: usize, h: usize, origin: (i32, i32), color: bool) -> Option<Bitmap> {
    let alpha = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if alpha(x, y) != 0 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 == 0 {
        return None;
    }
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0) * if color { 4 } else { 1 });
    for y in y0..y1 {
        let row = &rgba[(y * w + x0) * 4..(y * w + x1) * 4];
        if color {
            pixels.extend_from_slice(row);
        } else {
            pixels.extend(row.as_chunks::<4>().0.iter().map(|p| p[3]));
        }
    }
    Some(Bitmap {
        left: origin.0 + x0 as i32,
        top: origin.1 + y0 as i32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
        pixels,
        color,
    })
}
