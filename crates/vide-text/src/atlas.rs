//! A growable texture atlas for rasterized glyphs.

use vide_scene::{PhysicalSize, PixelRect, Texture, TextureFormat};

/// Empty texels kept between glyphs so filtering never mixes neighbors.
const PADDING: u32 = 1;

struct Shelf {
    y: u32,
    height: u32,
    x: u32,
}

/// One atlas page packed in horizontal shelves.
///
/// Texels are written once and never overwritten. Growing or clearing
/// replaces the page with a new [`Texture`], so display lists built earlier
/// keep pointing at valid pixels.
pub(crate) struct Atlas {
    texture: Texture,
    shelves: Vec<Shelf>,
    next_y: u32,
    initial: u32,
    max: u32,
}

impl Atlas {
    pub fn new(format: TextureFormat, initial: u32, max: u32) -> Self {
        Self {
            texture: blank(initial, format),
            shelves: Vec::new(),
            next_y: 0,
            initial,
            max,
        }
    }

    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    /// Stores a glyph and returns where it went.
    ///
    /// Returns `None` if the glyph cannot fit even an empty page of the
    /// maximum size.
    pub fn insert(&mut self, width: u32, height: u32, pixels: &[u8]) -> Option<PixelRect> {
        if width + PADDING > self.max || height + PADDING > self.max {
            return None;
        }
        let rect = loop {
            if let Some(rect) = self.allocate(width, height) {
                break rect;
            }
            if self.texture.size().width < self.max {
                self.grow();
            } else {
                self.reset();
            }
        };
        self.texture.update(rect, pixels).ok()?;
        Some(rect)
    }

    pub fn reset(&mut self) {
        self.texture = blank(self.initial, self.texture.format());
        self.shelves.clear();
        self.next_y = 0;
    }

    fn allocate(&mut self, width: u32, height: u32) -> Option<PixelRect> {
        let side = self.texture.size().width;
        let (w, h) = (width + PADDING, height + PADDING);
        // Round shelf heights up so similar glyphs share shelves.
        let shelf_height = h.next_multiple_of(4).min(side);

        let best = self
            .shelves
            .iter_mut()
            .filter(|s| s.height >= h && s.height <= shelf_height + shelf_height / 2 + 4)
            .filter(|s| s.x + w <= side)
            .min_by_key(|s| s.height);
        if let Some(shelf) = best {
            let rect = PixelRect::new(shelf.x, shelf.y, width, height);
            shelf.x += w;
            return Some(rect);
        }
        if w > side || self.next_y + h > side {
            return None;
        }
        let shelf_height = shelf_height.min(side - self.next_y);
        let y = self.next_y;
        self.shelves.push(Shelf {
            y,
            height: shelf_height,
            x: w,
        });
        self.next_y += shelf_height;
        Some(PixelRect::new(0, y, width, height))
    }

    fn grow(&mut self) {
        let old = self.texture.size().width;
        let side = (old * 2).min(self.max);
        let grown = blank(side, self.texture.format());
        let used = self.next_y.min(old);
        if used > 0 {
            let len = (old * used) as usize * grown.format().bytes_per_pixel();
            self.texture.with_pixels(|pixels| {
                let _ = grown.update(PixelRect::new(0, 0, old, used), &pixels[..len]);
            });
        }
        self.texture = grown;
    }
}

fn blank(side: u32, format: TextureFormat) -> Texture {
    Texture::transparent(PhysicalSize::new(side, side), format)
        .expect("atlas sizes are within texture limits")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: PixelRect, b: PixelRect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn packs_without_overlap_and_grows() {
        let mut atlas = Atlas::new(TextureFormat::Alpha8, 32, 256);
        let first = atlas.texture().clone();
        let mut placed = Vec::new();
        for i in 0..60u32 {
            let (w, h) = (5 + i % 11, 6 + i % 13);
            let r = atlas
                .insert(w, h, &vec![i as u8 + 1; (w * h) as usize])
                .unwrap();
            assert!(placed.iter().all(|p| !overlaps(*p, r)));
            placed.push(r);
        }
        assert!(atlas.texture().size().width > 32);
        let side = atlas.texture().size().width;
        atlas.texture().with_pixels(|px| {
            for (i, r) in placed.iter().enumerate() {
                assert_eq!(px[(r.y * side + r.x) as usize], i as u8 + 1);
            }
        });
        // The original page still holds its contents.
        first.with_pixels(|px| assert_eq!(px[0], 1));
    }

    #[test]
    fn starts_over_when_full() {
        let mut atlas = Atlas::new(TextureFormat::Alpha8, 16, 16);
        atlas.insert(10, 10, &[1; 100]).unwrap();
        let old = atlas.texture().clone();
        assert_eq!(atlas.insert(10, 10, &[2; 100]).unwrap().x, 0);
        assert_ne!(&old, atlas.texture());
        old.with_pixels(|px| assert_eq!(px[0], 1));
        assert!(atlas.insert(16, 16, &[0; 256]).is_none());
    }
}
