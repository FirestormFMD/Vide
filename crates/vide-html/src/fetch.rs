//! HTTP and file loading for documents and images.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ureq::ResponseExt;

/// Limits applied to a document or image download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FetchLimits {
    /// Largest accepted body in bytes.
    pub max_bytes: usize,
    /// How long to wait for the whole request.
    pub timeout: Duration,
}

impl Default for FetchLimits {
    fn default() -> Self {
        Self {
            max_bytes: 4 * 1024 * 1024,
            timeout: Duration::from_secs(15),
        }
    }
}

/// A downloaded resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// Final URL after redirects.
    pub url: String,
    /// Response body.
    pub bytes: Vec<u8>,
    /// Content type, when the server sent one.
    pub content_type: Option<String>,
}

/// Why a fetch failed.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// The URL is not http, https or a local file.
    #[error("unsupported URL: {0}")]
    Unsupported(String),
    /// The resource is larger than the configured limit.
    #[error("resource is larger than {0} bytes")]
    TooLarge(usize),
    /// The request failed.
    #[error("{0}")]
    Failed(String),
}

/// Loads `url` from the network or the local filesystem.
///
/// `http` and `https` URLs are downloaded. `file` URLs and plain paths are
/// read from disk. Other schemes are rejected.
///
/// # Errors
///
/// Returns [`FetchError`] when the scheme is unsupported, the body is too
/// large, or the request fails.
pub fn fetch(url: &str, limits: FetchLimits) -> Result<Fetched, FetchError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(FetchError::Failed("empty URL".into()));
    }
    if let Some(path) = file_path(trimmed) {
        return read_file(&path, trimmed, limits);
    }
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err(FetchError::Unsupported(trimmed.to_owned()));
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(limits.timeout))
        .build()
        .new_agent();
    let mut response = agent
        .get(trimmed)
        .call()
        .map_err(|e| FetchError::Failed(e.to_string()))?;
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let final_url = response.get_uri().to_string();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(limits.max_bytes as u64)
        .read_to_vec()
        .map_err(|e| {
            let message = e.to_string();
            if message.contains("limit") {
                FetchError::TooLarge(limits.max_bytes)
            } else {
                FetchError::Failed(message)
            }
        })?;
    if bytes.len() > limits.max_bytes {
        return Err(FetchError::TooLarge(limits.max_bytes));
    }
    Ok(Fetched {
        url: if final_url.is_empty() {
            trimmed.to_owned()
        } else {
            final_url
        },
        bytes,
        content_type,
    })
}

fn file_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        return Some(PathBuf::from(rest));
    }
    let path = Path::new(url);
    if path.exists() {
        return Some(path.to_path_buf());
    }
    None
}

fn read_file(path: &Path, url: &str, limits: FetchLimits) -> Result<Fetched, FetchError> {
    let bytes = std::fs::read(path).map_err(|e| FetchError::Failed(e.to_string()))?;
    if bytes.len() > limits.max_bytes {
        return Err(FetchError::TooLarge(limits.max_bytes));
    }
    Ok(Fetched {
        url: url.to_owned(),
        bytes,
        content_type: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_schemes() {
        let err = fetch("javascript:alert(1)", FetchLimits::default()).unwrap_err();
        assert!(matches!(err, FetchError::Unsupported(_)));
    }
}
