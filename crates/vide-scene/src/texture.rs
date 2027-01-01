use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use crate::{PhysicalSize, PixelRect};

/// Largest width or height accepted for a [`Texture`].
///
/// Every Vulkan 1.3 device supports at least this size.
pub const MAX_TEXTURE_SIZE: u32 = 4096;

/// Number of recent updates remembered for partial uploads.
const HISTORY: usize = 256;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// How the texels of a [`Texture`] are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureFormat {
    /// Four bytes per texel: sRGB-encoded color with premultiplied alpha.
    Rgba8,
    /// One byte of coverage per texel, used for glyphs and masks.
    Alpha8,
    /// One byte per texel, used for a video luma plane.
    R8,
    /// Two bytes per texel, used for interleaved video chroma.
    Rg8,
}

impl TextureFormat {
    /// Returns the number of bytes in one texel.
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgba8 => 4,
            Self::Alpha8 | Self::R8 => 1,
            Self::Rg8 => 2,
        }
    }
}

/// Errors from creating or updating a [`Texture`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextureError {
    /// A side is zero or larger than [`MAX_TEXTURE_SIZE`].
    InvalidSize(PhysicalSize),
    /// The pixel data has the wrong length.
    WrongLength {
        /// Bytes required.
        expected: usize,
        /// Bytes supplied.
        actual: usize,
    },
    /// The region to update reaches outside the texture.
    OutOfBounds(PixelRect),
}

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize(s) => write!(
                f,
                "invalid texture size {}x{} (each side must be between 1 and {MAX_TEXTURE_SIZE})",
                s.width, s.height
            ),
            Self::WrongLength { expected, actual } => {
                write!(f, "expected {expected} bytes of pixel data, got {actual}")
            }
            Self::OutOfBounds(r) => write!(
                f,
                "region {}x{} at ({}, {}) is outside the texture",
                r.width, r.height, r.x, r.y
            ),
        }
    }
}

impl std::error::Error for TextureError {}

/// A shared handle to pixel data that can be drawn.
///
/// The pixels live in CPU memory. The renderer uploads them the first time
/// the texture is drawn, uploads only changed regions afterwards, and frees
/// the GPU copy once every handle is dropped. Cloning is cheap and clones
/// share the same pixels.
///
/// ```
/// use vide_scene::{PhysicalSize, Texture};
///
/// // Two opaque pixels, red and blue.
/// let pixels = [255, 0, 0, 255, 0, 0, 255, 255];
/// let texture = Texture::from_rgba8(PhysicalSize::new(2, 1), &pixels).unwrap();
/// assert_eq!(texture.size(), PhysicalSize::new(2, 1));
/// ```
#[derive(Clone)]
pub struct Texture(Arc<Inner>);

struct Inner {
    id: u64,
    size: PhysicalSize,
    format: TextureFormat,
    data: Mutex<Data>,
}

struct Data {
    pixels: Vec<u8>,
    version: u64,
    /// Regions changed by the most recent updates, oldest first.
    history: Vec<PixelRect>,
}

fn byte_len(size: PhysicalSize, format: TextureFormat) -> usize {
    size.area() as usize * format.bytes_per_pixel()
}

fn check_size(size: PhysicalSize) -> Result<(), TextureError> {
    let range = 1..=MAX_TEXTURE_SIZE;
    if range.contains(&size.width) && range.contains(&size.height) {
        Ok(())
    } else {
        Err(TextureError::InvalidSize(size))
    }
}

fn check_len(expected: usize, actual: usize) -> Result<(), TextureError> {
    if expected == actual {
        Ok(())
    } else {
        Err(TextureError::WrongLength { expected, actual })
    }
}

fn premultiply(pixels: &mut [u8]) {
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
}

impl Texture {
    /// Creates a texture from RGBA8 pixels with straight alpha.
    ///
    /// Pixels are tightly packed, top row first, as most image decoders
    /// produce them.
    ///
    /// # Errors
    ///
    /// Fails if a side is zero or above [`MAX_TEXTURE_SIZE`], or if `pixels`
    /// does not hold exactly four bytes per pixel.
    pub fn from_rgba8(size: PhysicalSize, pixels: &[u8]) -> Result<Self, TextureError> {
        check_size(size)?;
        check_len(byte_len(size, TextureFormat::Rgba8), pixels.len())?;
        let mut pixels = pixels.to_vec();
        premultiply(&mut pixels);
        Self::from_raw(size, TextureFormat::Rgba8, pixels)
    }

    /// Creates a texture from pixels already in `format`.
    ///
    /// For [`TextureFormat::Rgba8`] the color must be premultiplied.
    ///
    /// # Errors
    ///
    /// Fails for the same reasons as [`from_rgba8`](Self::from_rgba8).
    pub fn from_raw(
        size: PhysicalSize,
        format: TextureFormat,
        pixels: Vec<u8>,
    ) -> Result<Self, TextureError> {
        check_size(size)?;
        check_len(byte_len(size, format), pixels.len())?;
        Ok(Self(Arc::new(Inner {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            size,
            format,
            data: Mutex::new(Data {
                pixels,
                version: 0,
                history: Vec::new(),
            }),
        })))
    }

    /// Creates a fully transparent texture.
    ///
    /// # Errors
    ///
    /// Fails if a side is zero or above [`MAX_TEXTURE_SIZE`].
    pub fn transparent(size: PhysicalSize, format: TextureFormat) -> Result<Self, TextureError> {
        check_size(size)?;
        Self::from_raw(size, format, vec![0; byte_len(size, format)])
    }

    /// Returns an identifier unique within the process.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Returns the size in texels.
    pub fn size(&self) -> PhysicalSize {
        self.0.size
    }

    /// Returns the storage format.
    pub fn format(&self) -> TextureFormat {
        self.0.format
    }

    /// Returns the rectangle covering the whole texture.
    pub fn bounds(&self) -> PixelRect {
        PixelRect::new(0, 0, self.0.size.width, self.0.size.height)
    }

    /// Replaces the pixels in `region` for every handle to this texture.
    ///
    /// `pixels` is tightly packed in the texture's [`format`](Self::format).
    /// The renderer uploads the change before the next frame.
    ///
    /// # Errors
    ///
    /// Fails if `region` leaves the texture or `pixels` has the wrong length.
    pub fn update(&self, region: PixelRect, pixels: &[u8]) -> Result<(), TextureError> {
        if !region.fits_in(self.0.size) {
            return Err(TextureError::OutOfBounds(region));
        }
        check_len(byte_len(region.size(), self.0.format), pixels.len())?;
        if pixels.is_empty() {
            return Ok(());
        }
        let bpp = self.0.format.bytes_per_pixel();
        let stride = self.0.size.width as usize * bpp;
        let row_len = region.width as usize * bpp;
        let mut data = self.lock();
        for (row, src) in pixels.chunks_exact(row_len).enumerate() {
            let start = (region.y as usize + row) * stride + region.x as usize * bpp;
            data.pixels[start..start + row_len].copy_from_slice(src);
        }
        data.version += 1;
        if data.history.len() == HISTORY {
            data.history.remove(0);
        }
        data.history.push(region);
        Ok(())
    }

    /// Returns a counter that increases with every update.
    pub fn version(&self) -> u64 {
        self.lock().version
    }

    /// Calls `f` with the current pixels in the texture's storage format.
    ///
    /// `f` must not use this texture, or it will deadlock.
    pub fn with_pixels<R>(&self, f: impl FnOnce(&[u8]) -> R) -> R {
        f(&self.lock().pixels)
    }

    /// Copies out everything that changed after version `since`.
    ///
    /// Pass `None` to get the whole texture. Returns `None` when nothing
    /// changed. Renderers use this to keep GPU copies current.
    pub fn changes_since(&self, since: Option<u64>) -> Option<TextureUpdate> {
        let data = self.lock();
        let region = match since {
            Some(v) if v == data.version => return None,
            Some(v) if v < data.version && data.version - v <= data.history.len() as u64 => {
                let count = (data.version - v) as usize;
                data.history[data.history.len() - count..]
                    .iter()
                    .copied()
                    .reduce(PixelRect::union)
                    .unwrap_or_else(|| self.bounds())
            }
            _ => self.bounds(),
        };
        let bpp = self.0.format.bytes_per_pixel();
        let stride = self.0.size.width as usize * bpp;
        let row_len = region.width as usize * bpp;
        let mut pixels = Vec::with_capacity(row_len * region.height as usize);
        for row in region.y..region.y + region.height {
            let start = row as usize * stride + region.x as usize * bpp;
            pixels.extend_from_slice(&data.pixels[start..start + row_len]);
        }
        Some(TextureUpdate {
            version: data.version,
            region,
            pixels,
        })
    }

    /// Returns a handle that does not keep the texture alive.
    pub fn downgrade(&self) -> WeakTexture {
        WeakTexture(Arc::downgrade(&self.0))
    }

    fn lock(&self) -> MutexGuard<'_, Data> {
        self.0.data.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PartialEq for Texture {
    /// Two handles are equal when they refer to the same texture.
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Eq for Texture {}

impl fmt::Debug for Texture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Texture")
            .field("id", &self.0.id)
            .field("size", &self.0.size)
            .field("format", &self.0.format)
            .finish()
    }
}

/// Changed pixels returned by [`Texture::changes_since`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureUpdate {
    /// The version these pixels belong to.
    pub version: u64,
    /// The changed region.
    pub region: PixelRect,
    /// Tightly packed pixels for `region`.
    pub pixels: Vec<u8>,
}

/// A non-owning reference to a [`Texture`].
#[derive(Clone, Debug)]
pub struct WeakTexture(Weak<Inner>);

impl WeakTexture {
    /// Returns `true` while any [`Texture`] handle exists.
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_input() {
        assert!(matches!(
            Texture::from_rgba8(PhysicalSize::new(0, 1), &[]),
            Err(TextureError::InvalidSize(_))
        ));
        assert!(matches!(
            Texture::from_rgba8(PhysicalSize::new(MAX_TEXTURE_SIZE + 1, 1), &[]),
            Err(TextureError::InvalidSize(_))
        ));
        assert_eq!(
            Texture::from_rgba8(PhysicalSize::new(1, 1), &[0; 3]),
            Err(TextureError::WrongLength {
                expected: 4,
                actual: 3
            })
        );
        let t = Texture::transparent(PhysicalSize::new(4, 4), TextureFormat::Alpha8).unwrap();
        assert!(t.update(PixelRect::new(3, 3, 2, 1), &[0; 2]).is_err());
        assert!(
            t.update(PixelRect::new(u32::MAX, 0, 2, 1), &[0; 2])
                .is_err()
        );
        assert!(t.update(PixelRect::new(0, 0, 2, 1), &[0; 1]).is_err());
    }

    #[test]
    fn premultiplies_straight_alpha() {
        let t = Texture::from_rgba8(PhysicalSize::new(1, 1), &[255, 100, 0, 128]).unwrap();
        t.with_pixels(|p| assert_eq!(p, [128, 50, 0, 128]));
    }

    #[test]
    fn reports_partial_changes() {
        let t = Texture::transparent(PhysicalSize::new(8, 8), TextureFormat::Alpha8).unwrap();
        let full = t.changes_since(None).unwrap();
        assert_eq!(full.pixels.len(), 64);
        assert!(t.changes_since(Some(full.version)).is_none());

        t.update(PixelRect::new(1, 1, 1, 1), &[9]).unwrap();
        t.update(PixelRect::new(3, 2, 1, 1), &[7]).unwrap();
        let change = t.changes_since(Some(0)).unwrap();
        assert_eq!(change.region, PixelRect::new(1, 1, 3, 2));
        assert_eq!(change.pixels, [9, 0, 0, 0, 0, 7]);

        for _ in 0..HISTORY + 1 {
            t.update(PixelRect::new(0, 0, 1, 1), &[1]).unwrap();
        }
        assert_eq!(t.changes_since(Some(0)).unwrap().region, t.bounds());
    }

    #[test]
    fn weak_handle_tracks_lifetime() {
        let t = Texture::transparent(PhysicalSize::new(1, 1), TextureFormat::Rgba8).unwrap();
        let weak = t.downgrade();
        assert!(weak.is_alive());
        drop(t);
        assert!(!weak.is_alive());
    }
}
