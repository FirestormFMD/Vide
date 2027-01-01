//! Antialiased CPU drawing for chart marks.

use vide_scene::{Color, Rect};

/// Premultiplied RGBA pixels. Drawing takes logical coordinates.
pub(super) struct Canvas {
    width: i32,
    height: i32,
    scale: f32,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, scale: f32, background: Color) -> Self {
        Self {
            width: width as i32,
            height: height as i32,
            scale,
            pixels: vec![background.to_premultiplied_f32(); (width * height) as usize],
        }
    }

    /// Blends `color` over the pixels in a physical box.
    fn shade(
        &mut self,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
        color: Color,
        coverage: impl Fn(f32, f32) -> f32,
    ) {
        let src = color.to_premultiplied_f32();
        let xa = (x0.floor() as i32).max(0);
        let ya = (y0.floor() as i32).max(0);
        let xb = (x1.ceil() as i32).min(self.width);
        let yb = (y1.ceil() as i32).min(self.height);
        for y in ya..yb {
            for x in xa..xb {
                let c = coverage(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                if c <= 0.0 {
                    continue;
                }
                let dst = &mut self.pixels[(y * self.width + x) as usize];
                let keep = 1.0 - src[3] * c;
                for i in 0..4 {
                    dst[i] = src[i] * c + dst[i] * keep;
                }
            }
        }
    }

    pub fn rect(&mut self, r: Rect, color: Color) {
        let s = self.scale;
        let (x0, y0, x1, y1) = (r.x * s, r.y * s, r.right() * s, r.bottom() * s);
        self.shade((x0, y0, x1, y1), color, |x, y| {
            let w = (x1.min(x + 0.5) - x0.max(x - 0.5)).max(0.0);
            let h = (y1.min(y + 0.5) - y0.max(y - 0.5)).max(0.0);
            w * h
        });
    }

    /// A crisp horizontal rule centred near `y`.
    pub fn rule(&mut self, x: f32, y: f32, width: f32, thickness: f32, color: Color) {
        let s = self.scale;
        let t = (thickness * s).round().max(1.0);
        let top = (y * s - t / 2.0).round();
        self.rect(Rect::new(x, top / s, width, t / s), color);
    }

    pub fn disk(&mut self, (x, y): (f32, f32), radius: f32, color: Color) {
        self.line((x, y), (x, y), radius * 2.0, color);
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), thickness: f32, color: Color) {
        let s = self.scale;
        let (ax, ay, bx, by) = (a.0 * s, a.1 * s, b.0 * s, b.1 * s);
        let r = thickness * s / 2.0;
        let pad = r + 1.0;
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let bounds = (
            ax.min(bx) - pad,
            ay.min(by) - pad,
            ax.max(bx) + pad,
            ay.max(by) + pad,
        );
        self.shade(bounds, color, |x, y| {
            let t = if len2 > 0.0 {
                (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = (x - ax - dx * t).hypot(y - ay - dy * t);
            r - d + 0.5
        });
    }

    /// A pie slice. Angles run clockwise from twelve o'clock, in radians.
    pub fn slice(&mut self, (cx, cy): (f32, f32), radius: f32, start: f32, end: f32, c: Color) {
        let s = self.scale;
        let (cx, cy, r) = (cx * s, cy * s, radius * s);
        let full = end - start >= std::f32::consts::TAU - 1e-4;
        self.shade((cx - r, cy - r, cx + r, cy + r), c, |x, y| {
            let (dx, dy) = (x - cx, y - cy);
            let d = dx.hypot(dy);
            let edge = (r - d + 0.5).clamp(0.0, 1.0);
            if edge <= 0.0 || full {
                return edge;
            }
            let angle = super::pie_angle(dx, dy);
            if angle >= start && angle < end {
                edge
            } else {
                0.0
            }
        });
    }

    pub fn into_rgba8(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for [r, g, b, a] in self.pixels {
            let k = if a > 0.0 { 1.0 / a } else { 0.0 };
            for v in [r * k, g * k, b * k, a] {
                out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        out
    }
}
