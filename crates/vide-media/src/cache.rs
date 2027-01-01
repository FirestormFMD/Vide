//! Shared LRU cache of decoded images.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::decode::{DecodeError, Decoded, ImageLimits, ImageSource, decode_with};

/// Cache sizing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageCacheConfig {
    /// Approximate CPU memory budget in bytes.
    pub max_bytes: usize,
}

impl Default for ImageCacheConfig {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
        }
    }
}

struct Entry {
    decoded: Decoded,
    bytes: usize,
    last_used: u64,
}

struct Inner {
    entries: HashMap<ImageSource, Entry>,
    bytes: usize,
    clock: u64,
    config: ImageCacheConfig,
    limits: ImageLimits,
}

/// Process-wide image cache.
pub struct ImageCache {
    inner: Mutex<Inner>,
}

impl ImageCache {
    /// Creates an empty cache.
    pub fn new(config: ImageCacheConfig) -> Self {
        Self {
            inner: Mutex::new(Inner {
                entries: HashMap::new(),
                bytes: 0,
                clock: 0,
                config,
                limits: ImageLimits::default(),
            }),
        }
    }

    /// Returns the shared cache used by image widgets.
    pub fn shared() -> &'static ImageCache {
        static CACHE: OnceLock<ImageCache> = OnceLock::new();
        CACHE.get_or_init(|| ImageCache::new(ImageCacheConfig::default()))
    }

    /// Returns a cached image or decodes and stores it.
    pub fn get_or_decode(&self, source: &ImageSource) -> Result<Decoded, DecodeError> {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.clock += 1;
            let clock = inner.clock;
            if let Some(entry) = inner.entries.get_mut(source) {
                entry.last_used = clock;
                return Ok(entry.decoded.clone());
            }
        }
        let decoded = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            decode_with(source, inner.limits)?
        };
        let bytes = decoded_bytes(&decoded);
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.clock += 1;
        inner.bytes += bytes;
        let clock = inner.clock;
        inner.entries.insert(
            source.clone(),
            Entry {
                decoded: decoded.clone(),
                bytes,
                last_used: clock,
            },
        );
        evict(&mut inner);
        Ok(decoded)
    }

    /// Removes every cached image.
    pub fn clear(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.entries.clear();
        inner.bytes = 0;
    }
}

fn decoded_bytes(decoded: &Decoded) -> usize {
    match decoded {
        Decoded::Still(image) => image.size.area() as usize * 4,
        Decoded::Animated(animation) => animation
            .frames
            .iter()
            .map(|(image, _)| image.size.area() as usize * 4)
            .sum(),
    }
}

fn evict(inner: &mut Inner) {
    while inner.bytes > inner.config.max_bytes && inner.entries.len() > 1 {
        let Some(oldest) = inner
            .entries
            .iter()
            .min_by_key(|(_, e)| e.last_used)
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        if let Some(entry) = inner.entries.remove(&oldest) {
            inner.bytes = inner.bytes.saturating_sub(entry.bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::ImageSource;

    #[test]
    fn reuses_a_cached_decode() {
        let cache = ImageCache::new(ImageCacheConfig { max_bytes: 1024 });
        let source = ImageSource::pixels(1, 1, vec![1, 2, 3, 255]);
        let first = cache.get_or_decode(&source).unwrap();
        let second = cache.get_or_decode(&source).unwrap();
        match (first, second) {
            (Decoded::Still(a), Decoded::Still(b)) => assert_eq!(a.texture.id(), b.texture.id()),
            _ => panic!("expected still images"),
        }
    }
}
