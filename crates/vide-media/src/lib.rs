//! Image loading, caching and video playback for Vide.
//!
//! Applications use these types through the `vide` crate.

#![forbid(unsafe_code)]

#[cfg(feature = "images")]
mod cache;
#[cfg(feature = "images")]
mod decode;
#[cfg(feature = "video")]
mod video;

#[cfg(feature = "images")]
pub use cache::{ImageCache, ImageCacheConfig};
#[cfg(feature = "images")]
pub use decode::{
    Animation, DecodeError, Decoded, DecodedImage, ImageLimits, ImageSource, decode, decode_path,
    decode_with, is_svg, rasterize_svg, source_bytes,
};
#[cfg(feature = "video")]
pub use video::{
    PlaybackState, VideoBackend, VideoCapabilities, VideoError, VideoFrameData, VideoPlayerHandle,
};

/// Crate-level result type.
pub type Result<T, E = DecodeError> = std::result::Result<T, E>;
