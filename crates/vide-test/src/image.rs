use std::fs;
use std::io::Cursor;
use std::path::Path;

use vide_scene::PhysicalSize;

use crate::TestError;

/// An RGBA8 image held in memory.
///
/// ```
/// use vide_scene::PhysicalSize;
/// use vide_test::Image;
///
/// let image = Image::from_rgba(PhysicalSize::new(1, 1), vec![10, 20, 30, 255]).unwrap();
/// assert_eq!(image.pixel(0, 0), Some([10, 20, 30, 255]));
/// assert_eq!(Image::from_png(&image.to_png().unwrap()).unwrap(), image);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    size: PhysicalSize,
    pixels: Vec<u8>,
}

impl Image {
    /// Wraps tightly packed RGBA8 pixels, four bytes each, top row first.
    ///
    /// # Errors
    ///
    /// Fails if `size` is empty or `pixels` has the wrong length.
    pub fn from_rgba(size: PhysicalSize, pixels: Vec<u8>) -> Result<Self, TestError> {
        if size.is_empty() || size.area().checked_mul(4) != Some(pixels.len() as u64) {
            return Err(TestError::Image(format!(
                "{} bytes do not fit a {}x{} RGBA image",
                pixels.len(),
                size.width,
                size.height
            )));
        }
        Ok(Self { size, pixels })
    }

    /// Returns the image size.
    pub fn size(&self) -> PhysicalSize {
        self.size
    }

    /// Returns the raw RGBA8 bytes.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the pixel at `(x, y)`, or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        let i = (y as usize * self.size.width as usize + x as usize) * 4;
        self.pixels.get(i..i + 4)?.try_into().ok()
    }

    /// Encodes the image as PNG.
    ///
    /// # Errors
    ///
    /// Fails if the encoder rejects the image.
    pub fn to_png(&self) -> Result<Vec<u8>, TestError> {
        let err = |e: png::EncodingError| TestError::Image(e.to_string());
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.size.width, self.size.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        let mut writer = encoder.write_header().map_err(err)?;
        writer.write_image_data(&self.pixels).map_err(err)?;
        writer.finish().map_err(err)?;
        Ok(out)
    }

    /// Decodes a PNG into RGBA8.
    ///
    /// # Errors
    ///
    /// Fails if `bytes` is not a valid PNG.
    pub fn from_png(bytes: &[u8]) -> Result<Self, TestError> {
        let err = |e: png::DecodingError| TestError::Image(e.to_string());
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(err)?;
        let len = reader
            .output_buffer_size()
            .ok_or_else(|| TestError::Image("PNG is too large".into()))?;
        let mut buf = vec![0; len];
        let info = reader.next_frame(&mut buf).map_err(err)?;
        buf.truncate(info.buffer_size());
        let pixels = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::Rgb => buf
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::GrayscaleAlpha => buf
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            png::ColorType::Indexed => {
                return Err(TestError::Image("unexpanded indexed PNG".into()));
            }
        };
        Self::from_rgba(PhysicalSize::new(info.width, info.height), pixels)
    }

    /// Writes the image to a PNG file, creating parent directories.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<(), TestError> {
        let path = path.as_ref();
        let io = |source| TestError::Io {
            path: path.to_owned(),
            source,
        };
        let bytes = self.to_png()?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(io)?;
        }
        fs::write(path, bytes).map_err(io)
    }

    /// Reads a PNG file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or decoded.
    pub fn load_png(path: impl AsRef<Path>) -> Result<Self, TestError> {
        let path = path.as_ref();
        let bytes = fs::read(path).map_err(|source| TestError::Io {
            path: path.to_owned(),
            source,
        })?;
        Self::from_png(&bytes)
    }
}
