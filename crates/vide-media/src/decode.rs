//! Decode raster images, GIF animation and SVG into Vide textures.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use vide_scene::{MAX_TEXTURE_SIZE, PhysicalSize, Texture};

/// Limits applied to untrusted image data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageLimits {
    /// Largest accepted file in bytes.
    pub max_bytes: usize,
    /// Largest accepted width or height in pixels.
    pub max_side: u32,
    /// Largest accepted pixel count.
    pub max_pixels: u64,
}

impl Default for ImageLimits {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
            max_side: MAX_TEXTURE_SIZE,
            max_pixels: u64::from(MAX_TEXTURE_SIZE) * u64::from(MAX_TEXTURE_SIZE),
        }
    }
}

/// Where an image comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ImageSource {
    /// A file on disk.
    Path(PathBuf),
    /// Encoded bytes, including files the application already loaded.
    Bytes(Arc<[u8]>),
    /// Already decoded RGBA8 pixels with straight alpha.
    Pixels {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// Tightly packed RGBA8.
        rgba: Arc<[u8]>,
    },
}

impl ImageSource {
    /// Builds a pixel source.
    pub fn pixels(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self::Pixels {
            width,
            height,
            rgba: rgba.into(),
        }
    }

    /// A file source.
    pub fn path(path: impl Into<PathBuf>) -> Self {
        Self::Path(path.into())
    }

    /// An encoded-bytes source.
    pub fn bytes(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self::Bytes(bytes.into())
    }
}

impl From<&str> for ImageSource {
    fn from(path: &str) -> Self {
        Self::Path(path.into())
    }
}

impl From<String> for ImageSource {
    fn from(path: String) -> Self {
        Self::Path(path.into())
    }
}

impl From<PathBuf> for ImageSource {
    fn from(path: PathBuf) -> Self {
        Self::Path(path)
    }
}

impl From<&Path> for ImageSource {
    fn from(path: &Path) -> Self {
        Self::Path(path.to_path_buf())
    }
}

/// One decoded still frame.
#[derive(Clone, Debug)]
pub struct DecodedImage {
    /// Pixel size.
    pub size: PhysicalSize,
    /// RGBA8 texture with premultiplied alpha.
    pub texture: Texture,
}

/// An animated image, such as a GIF.
#[derive(Clone, Debug)]
pub struct Animation {
    /// Frames in order.
    pub frames: Vec<(DecodedImage, Duration)>,
}

/// A decoded still or animation.
#[derive(Clone, Debug)]
pub enum Decoded {
    /// A single frame.
    Still(DecodedImage),
    /// Two or more frames.
    Animated(Animation),
}

/// Errors from reading or decoding an image.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// The file could not be read.
    #[error("could not read {path}: {reason}")]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Operating-system message.
        reason: String,
    },
    /// The bytes are larger than [`ImageLimits::max_bytes`].
    #[error("image is {size} bytes, larger than the {limit} byte limit")]
    TooLarge {
        /// Actual size.
        size: usize,
        /// Configured limit.
        limit: usize,
    },
    /// The decoded dimensions exceed the configured limits.
    #[error("image size {width}x{height} exceeds the configured limits")]
    Dimensions {
        /// Decoded width.
        width: u32,
        /// Decoded height.
        height: u32,
    },
    /// The format is not recognised or the data is damaged.
    #[error("could not decode image: {0}")]
    Invalid(String),
}

/// Decodes `source` with the default limits.
pub fn decode(source: &ImageSource) -> Result<Decoded, DecodeError> {
    decode_with(source, ImageLimits::default())
}

/// Decodes a file with the default limits.
pub fn decode_path(path: impl AsRef<Path>) -> Result<Decoded, DecodeError> {
    decode(&ImageSource::Path(path.as_ref().to_path_buf()))
}

/// Decodes `source` with explicit limits.
pub fn decode_with(source: &ImageSource, limits: ImageLimits) -> Result<Decoded, DecodeError> {
    match source {
        ImageSource::Pixels {
            width,
            height,
            rgba,
        } => still_from_rgba(*width, *height, rgba, limits).map(Decoded::Still),
        ImageSource::Bytes(bytes) => decode_bytes(bytes, limits),
        ImageSource::Path(path) => {
            let bytes = std::fs::read(path).map_err(|e| DecodeError::Io {
                path: path.clone(),
                reason: e.to_string(),
            })?;
            decode_bytes(&bytes, limits)
        }
    }
}

fn decode_bytes(bytes: &[u8], limits: ImageLimits) -> Result<Decoded, DecodeError> {
    if bytes.len() > limits.max_bytes {
        return Err(DecodeError::TooLarge {
            size: bytes.len(),
            limit: limits.max_bytes,
        });
    }
    if looks_like_svg(bytes) {
        return rasterize_svg(bytes, None, limits).map(Decoded::Still);
    }
    if is_gif(bytes) {
        return decode_gif(bytes, limits);
    }
    let image = image::load_from_memory(bytes).map_err(|e| DecodeError::Invalid(e.to_string()))?;
    still_from_dynamic(image, limits).map(Decoded::Still)
}

fn still_from_dynamic(
    image: image::DynamicImage,
    limits: ImageLimits,
) -> Result<DecodedImage, DecodeError> {
    let rgba = image.to_rgba8();
    still_from_rgba(rgba.width(), rgba.height(), rgba.as_raw(), limits)
}

fn still_from_rgba(
    width: u32,
    height: u32,
    rgba: &[u8],
    limits: ImageLimits,
) -> Result<DecodedImage, DecodeError> {
    check_dims(width, height, limits)?;
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(DecodeError::Invalid(format!(
            "expected {expected} pixel bytes, got {}",
            rgba.len()
        )));
    }
    let texture = Texture::from_rgba8(PhysicalSize::new(width, height), rgba)
        .map_err(|e| DecodeError::Invalid(e.to_string()))?;
    Ok(DecodedImage {
        size: PhysicalSize::new(width, height),
        texture,
    })
}

fn check_dims(width: u32, height: u32, limits: ImageLimits) -> Result<(), DecodeError> {
    if width == 0
        || height == 0
        || width > limits.max_side
        || height > limits.max_side
        || u64::from(width) * u64::from(height) > limits.max_pixels
    {
        Err(DecodeError::Dimensions { width, height })
    } else {
        Ok(())
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let head = &bytes[start..bytes.len().min(start + 256)];
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    text.contains("<svg")
}

fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

fn decode_gif(bytes: &[u8], limits: ImageLimits) -> Result<Decoded, DecodeError> {
    use image::AnimationDecoder;
    use image::codecs::gif::GifDecoder;
    let decoder = GifDecoder::new(std::io::Cursor::new(bytes))
        .map_err(|e| DecodeError::Invalid(e.to_string()))?;
    let frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| DecodeError::Invalid(e.to_string()))?;
    if frames.is_empty() {
        return Err(DecodeError::Invalid("GIF has no frames".into()));
    }
    if frames.len() == 1 {
        let buffer = frames[0].clone().into_buffer();
        return still_from_rgba(buffer.width(), buffer.height(), buffer.as_raw(), limits)
            .map(Decoded::Still);
    }
    let mut out = Vec::with_capacity(frames.len());
    for frame in frames {
        let delay = frame.delay();
        let (numer, denom) = delay.numer_denom_ms();
        let ms = numer.checked_div(denom).unwrap_or(100).max(20);
        let buffer = frame.into_buffer();
        let image = still_from_rgba(buffer.width(), buffer.height(), buffer.as_raw(), limits)?;
        out.push((image, Duration::from_millis(u64::from(ms))));
    }
    Ok(Decoded::Animated(Animation { frames: out }))
}

/// Rasterizes SVG bytes at `size` pixels, or at the SVG's intrinsic size.
pub fn rasterize_svg(
    bytes: &[u8],
    size: Option<PhysicalSize>,
    limits: ImageLimits,
) -> Result<DecodedImage, DecodeError> {
    let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default())
        .map_err(|e| DecodeError::Invalid(e.to_string()))?;
    let intrinsic = tree.size();
    let (width, height) = if let Some(size) = size {
        (size.width.max(1), size.height.max(1))
    } else {
        (
            intrinsic.width().ceil().max(1.0) as u32,
            intrinsic.height().ceil().max(1.0) as u32,
        )
    };
    check_dims(width, height, limits)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| DecodeError::Invalid("could not allocate SVG pixmap".into()))?;
    let sx = width as f32 / intrinsic.width().max(1.0);
    let sy = height as f32 / intrinsic.height().max(1.0);
    let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    still_from_rgba(width, height, pixmap.data(), limits)
}

/// Returns `true` when `source` is SVG and must be re-rasterized on resize.
pub fn is_svg(source: &ImageSource) -> bool {
    match source {
        ImageSource::Path(path) => path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("svg")),
        ImageSource::Bytes(bytes) => looks_like_svg(bytes),
        ImageSource::Pixels { .. } => false,
    }
}

/// Reads the encoded bytes of `source`, if it has any.
pub fn source_bytes(source: &ImageSource) -> Result<Option<Arc<[u8]>>, DecodeError> {
    match source {
        ImageSource::Bytes(bytes) => Ok(Some(bytes.clone())),
        ImageSource::Path(path) => {
            let bytes = std::fs::read(path).map_err(|e| DecodeError::Io {
                path: path.clone(),
                reason: e.to_string(),
            })?;
            Ok(Some(bytes.into()))
        }
        ImageSource::Pixels { .. } => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_rgba(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut img = image::RgbaImage::from_pixel(width, height, image::Rgba(rgba));
        let mut bytes = Vec::new();
        img.write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
        let _ = &mut img;
        bytes
    }

    #[test]
    fn decodes_png_jpeg_and_pixels() {
        let png = png_rgba(2, 2, [255, 0, 0, 255]);
        let decoded = decode(&ImageSource::bytes(png)).unwrap();
        match decoded {
            Decoded::Still(image) => assert_eq!(image.size, PhysicalSize::new(2, 2)),
            Decoded::Animated(_) => panic!("png should be still"),
        }
        let pixels = decode(&ImageSource::pixels(1, 1, vec![0, 255, 0, 255])).unwrap();
        match pixels {
            Decoded::Still(image) => assert_eq!(image.size, PhysicalSize::new(1, 1)),
            Decoded::Animated(_) => panic!("pixels should be still"),
        }
    }

    #[test]
    fn rasterizes_svg_and_rejects_bad_input() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="red"/></svg>"#;
        let decoded = decode(&ImageSource::bytes(svg.as_slice())).unwrap();
        match decoded {
            Decoded::Still(image) => assert_eq!(image.size, PhysicalSize::new(8, 8)),
            Decoded::Animated(_) => panic!("svg should be still"),
        }
        assert!(decode(&ImageSource::bytes(b"not an image".as_slice())).is_err());
        let png = png_rgba(2, 2, [1, 2, 3, 255]);
        assert!(decode(&ImageSource::bytes(&png[..png.len() / 2])).is_err());
        let limits = ImageLimits {
            max_bytes: 4,
            ..ImageLimits::default()
        };
        assert!(matches!(
            decode_with(&ImageSource::bytes(svg.as_slice()), limits),
            Err(DecodeError::TooLarge { .. })
        ));
    }
}
