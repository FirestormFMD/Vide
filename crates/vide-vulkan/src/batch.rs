//! Turns a display list into GPU instances and scissored draw batches.

use vide_scene::{
    Brush, Clip, Color, Corners, DrawCommand, GlyphRun, GradientKind, ImageDraw, PhysicalSize,
    PixelRect, Quad, Rect, Shadow, Texture, TextureFormat, VideoDraw,
};

use crate::VulkanError;

const KIND_QUAD: u32 = 0;
const KIND_SHADOW: u32 = 1;
const KIND_MASK: u32 = 2;
const KIND_IMAGE: u32 = 3;
const KIND_VIDEO: u32 = 4;

const FILL_SOLID: u32 = 0;
const FILL_LINEAR: u32 = 1;
const FILL_RADIAL: u32 = 2;

/// Coordinates beyond this are clamped so arithmetic stays finite.
const LIMIT: f32 = 1.0e7;

/// One quad instance. Must match `Instance` in `shaders/quad.glsl`.
#[derive(Clone, Copy, Default)]
struct Instance {
    rect: [f32; 4],
    radii: [f32; 4],
    color: [f32; 4],
    color2: [f32; 4],
    params: [f32; 4],
    params2: [f32; 4],
    ids: [u32; 4],
}

/// A scissor rectangle in physical pixels: left, top, right, bottom.
pub(crate) type Scissor = [u32; 4];

/// A run of consecutive instances sharing one scissor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Batch {
    pub scissor: Scissor,
    pub first: u32,
    pub count: u32,
}

/// Serialized frame data. Each buffer is a sequence of 16-byte words.
#[derive(Default)]
pub(crate) struct FrameData {
    pub instances: Vec<u8>,
    pub stops: Vec<u8>,
    pub clips: Vec<u8>,
    pub batches: Vec<Batch>,
    instance_count: u32,
    stop_count: u32,
    clip_count: u32,
}

fn put(out: &mut Vec<u8>, words: [f32; 4]) {
    for w in words {
        out.extend_from_slice(&w.to_ne_bytes());
    }
}

fn put_u(out: &mut Vec<u8>, words: [u32; 4]) {
    for w in words {
        out.extend_from_slice(&w.to_ne_bytes());
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-LIMIT, LIMIT)
    } else {
        0.0
    }
}

fn arr(r: Rect) -> [f32; 4] {
    [r.x, r.y, r.width, r.height]
}

fn texels(r: PixelRect) -> [f32; 4] {
    [r.x as f32, r.y as f32, r.width as f32, r.height as f32]
}

fn valid_source(texture: &Texture, r: PixelRect) -> bool {
    !r.size().is_empty() && r.fits_in(texture.size())
}

fn visible(color: Color) -> bool {
    color.to_f32()[3] > 0.0
}

#[derive(Clone, Copy)]
struct ClipState {
    scissor: Scissor,
    /// Index + 1 of the innermost rounded clip, or 0.
    rounded: u32,
}

struct Builder<'a, F> {
    data: &'a mut FrameData,
    scale: f32,
    stack: Vec<ClipState>,
    root: ClipState,
    slot: F,
}

impl FrameData {
    pub fn instance_count(&self) -> u32 {
        self.instance_count
    }

    /// Rebuilds the frame data from a flat command slice.
    pub fn build_commands(
        &mut self,
        commands: &[DrawCommand],
        scale: f32,
        target: PhysicalSize,
        slot: impl FnMut(&Texture) -> Result<u32, VulkanError>,
    ) -> Result<(), VulkanError> {
        self.instances.clear();
        self.stops.clear();
        self.clips.clear();
        self.batches.clear();
        self.instance_count = 0;
        self.stop_count = 0;
        self.clip_count = 0;

        let mut b = Builder {
            data: self,
            scale: scale.min(64.0),
            stack: Vec::new(),
            root: ClipState {
                scissor: [0, 0, target.width, target.height],
                rounded: 0,
            },
            slot,
        };
        for command in commands {
            match command {
                DrawCommand::PushClip(clip) => b.push_clip(*clip),
                DrawCommand::PopClip => {
                    b.stack.pop();
                }
                _ if b.hidden() => {}
                DrawCommand::Quad(q) => b.quad(q),
                DrawCommand::Shadow(s) => b.shadow(s),
                DrawCommand::Image(i) => b.image(i)?,
                DrawCommand::Video(v) => b.video(v)?,
                DrawCommand::Glyphs(g) => b.glyphs(g)?,
                _ => {}
            }
        }
        Ok(())
    }
}

impl<F: FnMut(&Texture) -> Result<u32, VulkanError>> Builder<'_, F> {
    fn clip(&self) -> ClipState {
        self.stack.last().copied().unwrap_or(self.root)
    }

    fn hidden(&self) -> bool {
        let [l, t, r, b] = self.clip().scissor;
        l >= r || t >= b
    }

    /// Converts to physical pixels, snapping edges to the pixel grid.
    fn snap(&self, r: Rect) -> Option<Rect> {
        if ![r.x, r.y, r.width, r.height].iter().all(|v| v.is_finite()) || r.is_empty() {
            return None;
        }
        let s = self.scale;
        let axis = |start: f32, len: f32| {
            let a = finite(start * s).round();
            let b = finite((start + len) * s).round();
            // Keep hairlines visible even when both edges round together.
            (a, (b - a).max(1.0))
        };
        let (x, w) = axis(r.x, r.width);
        let (y, h) = axis(r.y, r.height);
        Some(Rect::new(x, y, w, h))
    }

    fn radii(&self, c: Corners, r: Rect) -> [f32; 4] {
        c.map(|v| v * self.scale).fit(r.size()).to_array()
    }

    fn culled(&self, r: Rect, margin: f32) -> bool {
        let [l, t, right, b] = self.clip().scissor.map(|v| v as f32);
        r.right() + margin <= l
            || r.bottom() + margin <= t
            || r.x - margin >= right
            || r.y - margin >= b
    }

    fn emit(&mut self, mut inst: Instance) {
        let clip = self.clip();
        inst.ids[3] = clip.rounded;
        let out = &mut self.data.instances;
        for words in [
            inst.rect,
            inst.radii,
            inst.color,
            inst.color2,
            inst.params,
            inst.params2,
        ] {
            put(out, words);
        }
        put_u(out, inst.ids);
        let index = self.data.instance_count;
        self.data.instance_count += 1;
        match self.data.batches.last_mut() {
            Some(batch) if batch.scissor == clip.scissor => batch.count += 1,
            _ => self.data.batches.push(Batch {
                scissor: clip.scissor,
                first: index,
                count: 1,
            }),
        }
    }

    fn push_clip(&mut self, clip: Clip) {
        let mut state = self.clip();
        match self.snap(clip.rect) {
            None => state.scissor = [0; 4],
            Some(r) => {
                let [l, t, right, b] = state.scissor;
                // `as u32` saturates negative values to zero.
                let nl = (r.x as u32).clamp(l, right);
                let nt = (r.y as u32).clamp(t, b);
                let nr = (r.right() as u32).clamp(nl, right);
                let nb = (r.bottom() as u32).clamp(nt, b);
                state.scissor = [nl, nt, nr, nb];
                let radii = self.radii(clip.corners, r);
                if radii.iter().any(|&v| v > 0.0) {
                    put(&mut self.data.clips, arr(r));
                    put(&mut self.data.clips, radii);
                    put_u(&mut self.data.clips, [state.rounded, 0, 0, 0]);
                    self.data.clip_count += 1;
                    state.rounded = self.data.clip_count;
                }
            }
        }
        self.stack.push(state);
    }

    fn quad(&mut self, q: &Quad) {
        let Some(r) = self.snap(q.rect) else { return };
        if self.culled(r, 1.0) {
            return;
        }
        let mut inst = Instance {
            rect: arr(r),
            radii: self.radii(q.corners, r),
            ids: [KIND_QUAD, FILL_SOLID, 0, 0],
            ..Default::default()
        };
        let mut border_visible = false;
        if let Some(border) = q.border
            && border.width > 0.0
            && visible(border.color)
        {
            inst.params2[0] = finite(border.width * self.scale).round().max(1.0);
            inst.color2 = border.color.to_premultiplied_f32();
            border_visible = true;
        }

        let solid = match &q.fill {
            Brush::Solid(c) => Some(*c),
            Brush::Gradient(g) if g.stops().len() < 2 => {
                Some(g.stops().first().map_or(Color::TRANSPARENT, |s| s.color))
            }
            Brush::Gradient(g) => {
                match g.kind() {
                    GradientKind::Linear { angle } => {
                        let (sin, cos) = finite(angle).to_radians().sin_cos();
                        let (dx, dy) = (sin, -cos);
                        // The CSS gradient line: long enough that the corners
                        // land exactly on the first and last stops.
                        let len = (r.width * dx).abs() + (r.height * dy).abs();
                        let c = r.center();
                        inst.ids[1] = FILL_LINEAR;
                        inst.params = [
                            c.x - dx * len / 2.0,
                            c.y - dy * len / 2.0,
                            dx / len,
                            dy / len,
                        ];
                    }
                    GradientKind::Radial { center, radius } => {
                        let rx = (finite(radius.x) * r.width).abs().max(1e-3);
                        let ry = (finite(radius.y) * r.height).abs().max(1e-3);
                        inst.ids[1] = FILL_RADIAL;
                        inst.params = [
                            r.x + finite(center.x) * r.width,
                            r.y + finite(center.y) * r.height,
                            1.0 / rx,
                            1.0 / ry,
                        ];
                    }
                }
                inst.ids[2] = self.data.stop_count | ((g.stops().len() as u32) << 24);
                for stop in g.stops() {
                    put(&mut self.data.stops, stop.color.to_premultiplied_f32());
                    put(&mut self.data.stops, [stop.offset, 0.0, 0.0, 0.0]);
                    self.data.stop_count += 1;
                }
                None
            }
        };
        if let Some(c) = solid {
            if !visible(c) && !border_visible {
                return;
            }
            inst.color = c.to_premultiplied_f32();
        }
        self.emit(inst);
    }

    fn shadow(&mut self, s: &Shadow) {
        let Some(caster) = self.snap(s.rect) else {
            return;
        };
        if !visible(s.color) {
            return;
        }
        let spread = finite(s.spread * self.scale);
        let offset = (
            finite(s.offset.x * self.scale),
            finite(s.offset.y * self.scale),
        );
        // CSS defines the blur radius as twice the standard deviation.
        let sigma = (finite(s.blur * self.scale) / 2.0).clamp(0.0, 2048.0);
        let caster_radii = self.radii(s.corners, caster);
        if s.inset {
            // Positive spread shrinks the hole, which thickens the inner shadow.
            let hole = caster.inset(spread).offset(offset.0, offset.1);
            if self.culled(caster, 1.0) {
                return;
            }
            let [a, b, c, d] =
                caster_radii.map(|v| if v > 0.0 { (v - spread).max(0.0) } else { 0.0 });
            let hole_size = if hole.is_empty() {
                caster.size()
            } else {
                hole.size()
            };
            let hole_rect = if hole.is_empty() { caster } else { hole };
            self.emit(Instance {
                rect: arr(hole_rect),
                radii: Corners::new(a, b, c, d).fit(hole_size).to_array(),
                color: s.color.to_premultiplied_f32(),
                color2: arr(caster),
                params: [sigma, 0.0, 0.0, 0.0],
                params2: caster_radii,
                ids: [KIND_SHADOW, 1, 0, 0],
            });
            return;
        }
        let r = caster.inset(-spread).offset(offset.0, offset.1);
        if r.is_empty() {
            return;
        }
        if self.culled(r, sigma * 3.0 + 1.0) {
            return;
        }
        let [a, b, c, d] = caster_radii.map(|v| if v > 0.0 { (v + spread).max(0.0) } else { 0.0 });
        self.emit(Instance {
            rect: arr(r),
            radii: Corners::new(a, b, c, d).fit(r.size()).to_array(),
            color: s.color.to_premultiplied_f32(),
            color2: arr(caster),
            params: [sigma, 0.0, 0.0, 0.0],
            params2: caster_radii,
            ids: [KIND_SHADOW, 0, 0, 0],
        });
    }

    fn image(&mut self, i: &ImageDraw) -> Result<(), VulkanError> {
        let Some(r) = self.snap(i.rect) else {
            return Ok(());
        };
        let opacity = finite(i.opacity).clamp(0.0, 1.0);
        if opacity == 0.0 || !valid_source(&i.texture, i.source) || self.culled(r, 1.0) {
            return Ok(());
        }
        let slot = (self.slot)(&i.texture)?;
        let mut tint = i.tint;
        tint = tint.with_alpha(tint.to_f32()[3] * opacity);
        let mut inst = Instance {
            rect: arr(r),
            radii: self.radii(i.corners, r),
            color: tint.to_premultiplied_f32(),
            params: texels(i.source),
            ids: [KIND_IMAGE, slot, 0, 0],
            ..Default::default()
        };
        if i.texture.format() == TextureFormat::Alpha8 {
            // Coverage textures are drawn as white masks.
            inst.params2[0] = 1.0;
        }
        self.emit(inst);
        Ok(())
    }

    fn video(&mut self, v: &VideoDraw) -> Result<(), VulkanError> {
        let Some(r) = self.snap(v.rect) else {
            return Ok(());
        };
        let opacity = finite(v.opacity).clamp(0.0, 1.0);
        if opacity == 0.0 || self.culled(r, 1.0) {
            return Ok(());
        }
        if v.luma.format() == TextureFormat::Rgba8 {
            return self.image(
                &ImageDraw::new(&v.luma, v.rect)
                    .radius(v.corners)
                    .opacity(opacity),
            );
        }
        let luma = (self.slot)(&v.luma)?;
        let chroma = (self.slot)(&v.chroma)?;
        self.emit(Instance {
            rect: arr(r),
            radii: self.radii(v.corners, r),
            color: [opacity; 4],
            params: [
                v.luma.size().width as f32,
                v.luma.size().height as f32,
                v.chroma.size().width as f32,
                v.chroma.size().height as f32,
            ],
            params2: [
                if v.limited_range { 1.0 } else { 0.0 },
                if v.bt709 { 1.0 } else { 0.0 },
                0.0,
                0.0,
            ],
            ids: [KIND_VIDEO, luma, chroma, 0],
            ..Default::default()
        });
        Ok(())
    }

    fn glyphs(&mut self, g: &GlyphRun) -> Result<(), VulkanError> {
        if !visible(g.color) || g.glyphs.is_empty() {
            return Ok(());
        }
        let (kind, color) = match g.atlas.format() {
            TextureFormat::Alpha8 => (KIND_MASK, g.color.to_premultiplied_f32()),
            TextureFormat::Rgba8 => (KIND_IMAGE, [g.color.to_f32()[3]; 4]),
            TextureFormat::R8 | TextureFormat::Rg8 => return Ok(()),
        };
        let mut slot = None;
        for glyph in &g.glyphs {
            if !valid_source(&g.atlas, glyph.source) {
                continue;
            }
            let src = texels(glyph.source);
            let r = Rect::new(glyph.x as f32, glyph.y as f32, src[2], src[3]);
            if self.culled(r, 0.0) {
                continue;
            }
            let slot = match slot {
                Some(s) => s,
                None => *slot.insert((self.slot)(&g.atlas)?),
            };
            self.emit(Instance {
                rect: arr(r),
                color,
                params: src,
                ids: [kind, slot, 0, 0],
                ..Default::default()
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vide_scene::{DisplayList, Gradient};

    fn build(list: &DisplayList) -> FrameData {
        let mut data = FrameData::default();
        data.build_commands(
            list.commands(),
            list.scale(),
            PhysicalSize::new(100, 100),
            |_| Ok(0),
        )
        .unwrap();
        data
    }

    fn full() -> Rect {
        Rect::new(0.0, 0.0, 100.0, 100.0)
    }

    #[test]
    fn square_clips_split_batches_and_rounded_clips_do_not_need_to() {
        let mut list = DisplayList::default();
        list.fill_rect(full(), Color::WHITE);
        list.fill_rect(full(), Color::BLACK);
        list.push_clip(Rect::new(10.0, 10.0, 200.0, 50.0), 0.0);
        list.fill_rect(full(), Color::WHITE);
        list.push_clip(full(), 8.0);
        list.fill_rect(full(), Color::WHITE);
        list.pop_clip();
        list.pop_clip();
        list.pop_clip(); // Unbalanced pops are ignored.
        list.fill_rect(full(), Color::WHITE);
        let data = build(&list);
        let counts: Vec<_> = data.batches.iter().map(|b| (b.scissor, b.count)).collect();
        assert_eq!(
            counts,
            [
                ([0, 0, 100, 100], 2),
                ([10, 10, 100, 60], 2),
                ([0, 0, 100, 100], 1)
            ]
        );
        assert_eq!(data.clip_count, 1);
    }

    #[test]
    fn skips_invisible_and_invalid_commands() {
        let mut list = DisplayList::default();
        list.fill_rect(Rect::new(f32::NAN, 0.0, 10.0, 10.0), Color::WHITE);
        list.fill_rect(Rect::new(0.0, 0.0, -5.0, 10.0), Color::WHITE);
        list.fill_rect(Rect::new(500.0, 0.0, 10.0, 10.0), Color::WHITE);
        list.fill_rect(full(), Color::TRANSPARENT);
        list.fill_rect(full(), Gradient::linear_stops(0.0, []));
        list.push_clip(Rect::new(200.0, 200.0, 10.0, 10.0), 0.0);
        list.fill_rect(full(), Color::WHITE);
        list.pop_clip();
        let t = Texture::transparent(PhysicalSize::new(2, 2), TextureFormat::Rgba8).unwrap();
        list.image(ImageDraw::new(&t, full()).source(PixelRect::new(1, 1, 5, 5)));
        assert_eq!(build(&list).instance_count(), 0);
    }

    #[test]
    fn gradient_stops_are_recorded() {
        let mut list = DisplayList::default();
        list.fill_rect(full(), Gradient::linear(90.0, Color::BLACK, Color::WHITE));
        list.fill_rect(full(), Gradient::radial(Color::BLACK, Color::WHITE));
        let data = build(&list);
        assert_eq!(data.stop_count, 4);
        assert_eq!(data.instances.len(), 2 * 112);
    }
}
