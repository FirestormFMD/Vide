//! Test support for Vide: headless interaction, offscreen rendering and
//! image comparison.
//!
//! [`TestUi`] runs an interface without a window or GPU and drives it the
//! way a user would.
//!
//! [`ScreenshotHarness`] renders a [`DisplayList`] without a window, with
//! Vulkan validation on, and [`assert_matches_reference`] compares the result
//! with a PNG stored in the repository.
//!
//! ```no_run
//! use vide_scene::{Color, DisplayList, PhysicalSize};
//! use vide_test::{ScreenshotHarness, Tolerance, assert_matches_reference};
//!
//! let harness = ScreenshotHarness::new().expect("a Vulkan device");
//! let image = harness
//!     .capture(&DisplayList::new(Color::WHITE), PhysicalSize::new(32, 32))
//!     .unwrap();
//! assert_matches_reference(&image, "tests/reference/white.png", Tolerance::default());
//! harness.finish();
//! ```
//!
//! # Environment variables
//!
//! | Variable | Effect |
//! | --- | --- |
//! | `VIDE_REQUIRE_GPU=1` | [`ScreenshotHarness::new_or_skip`] fails when no GPU or validation layer exists. |
//! | `VIDE_UPDATE_SNAPSHOTS=1` | [`assert_matches_reference`] overwrites reference images. |
//! | `VIDE_SNAPSHOT_OUTPUT=<dir>` | Where failing output and diff images are written. |

#![forbid(unsafe_code)]

mod compare;
mod harness;
mod image;

use std::path::{Path, PathBuf};

use vide_scene::{DisplayList, PhysicalSize};
use vide_vulkan::{AdapterInfo, Renderer, RendererConfig, Validation, ValidationLog, VulkanError};

pub use compare::{Comparison, Tolerance, compare};
pub use harness::TestUi;
pub use image::Image;
pub use vide_core::{UiConfig, WidgetInfo};

/// Errors from the test harness.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TestError {
    /// Rendering failed.
    #[error(transparent)]
    Render(#[from] VulkanError),
    /// A file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// Image data was invalid or could not be encoded or decoded.
    #[error("invalid image: {0}")]
    Image(String),
}

pub(crate) fn env_flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Renders display lists offscreen under Vulkan validation.
#[derive(Debug)]
pub struct ScreenshotHarness {
    renderer: Renderer,
}

impl ScreenshotHarness {
    /// Creates a harness that requires the Vulkan validation layer.
    ///
    /// # Errors
    ///
    /// Fails when no suitable device or validation layer is available.
    pub fn new() -> Result<Self, TestError> {
        Self::with_validation(Validation::Required)
    }

    /// Creates a harness for a test, or returns `None` to skip it.
    ///
    /// Without `VIDE_REQUIRE_GPU`, a missing device skips the test and a
    /// missing validation layer is tolerated. With it, both are required.
    ///
    /// # Panics
    ///
    /// Panics if `VIDE_REQUIRE_GPU` is set and setup fails, or if setup fails
    /// for a reason other than missing Vulkan support.
    pub fn new_or_skip() -> Option<Self> {
        if env_flag("VIDE_REQUIRE_GPU") {
            return Some(Self::new().expect("VIDE_REQUIRE_GPU is set"));
        }
        match Self::with_validation(Validation::IfAvailable) {
            Ok(harness) => Some(harness),
            Err(TestError::Render(e)) if e.is_unsupported() => {
                eprintln!("skipping GPU test: {e}");
                None
            }
            Err(e) => panic!("could not create the screenshot harness: {e}"),
        }
    }

    fn with_validation(validation: Validation) -> Result<Self, TestError> {
        let renderer = Renderer::new_headless(&RendererConfig {
            app_name: "vide-test".into(),
            validation,
            ..RendererConfig::default()
        })?;
        Ok(Self { renderer })
    }

    /// Describes the device used for rendering.
    pub fn adapter(&self) -> &AdapterInfo {
        self.renderer.adapter()
    }

    /// Renders `list` at `size` and returns the resulting image.
    ///
    /// # Errors
    ///
    /// Fails if the size is invalid or rendering fails.
    pub fn capture(&self, list: &DisplayList, size: PhysicalSize) -> Result<Image, TestError> {
        let mut target = self.renderer.create_offscreen_target(size)?;
        Image::from_rgba(size, target.render(list)?)
    }

    /// Tears down the renderer and checks that validation stayed silent.
    ///
    /// # Panics
    ///
    /// Panics if the validation layer reported any error.
    pub fn finish(self) {
        let log: ValidationLog = self.renderer.validation_log();
        drop(self.renderer);
        let errors = log.errors();
        assert!(
            errors.is_empty(),
            "Vulkan validation errors:\n{}",
            errors.join("\n")
        );
    }
}

/// Asserts that `actual` matches the reference PNG at `reference`.
///
/// On a mismatch, the actual image and a diff are written to
/// `VIDE_SNAPSHOT_OUTPUT`, or to `vide-snapshots` in the system temporary
/// directory. Set `VIDE_UPDATE_SNAPSHOTS=1` to write `actual` as the new
/// reference.
///
/// # Panics
///
/// Panics if the images differ beyond `tolerance`, or if the reference is
/// missing or unreadable.
#[track_caller]
pub fn assert_matches_reference(actual: &Image, reference: impl AsRef<Path>, tolerance: Tolerance) {
    let reference = reference.as_ref();
    if env_flag("VIDE_UPDATE_SNAPSHOTS") {
        if let Err(e) = actual.save_png(reference) {
            panic!("could not update reference: {e}");
        }
        return;
    }
    let output = std::env::var_os("VIDE_SNAPSHOT_OUTPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("vide-snapshots"));
    if let Err(message) = check_reference(actual, reference, tolerance, &output) {
        panic!("{message}");
    }
}

fn check_reference(
    actual: &Image,
    reference: &Path,
    tolerance: Tolerance,
    output: &Path,
) -> Result<(), String> {
    let stem = reference
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "snapshot".into());
    let actual_path = output.join(format!("{stem}.actual.png"));
    let save = |image: &Image, path: &Path| match image.save_png(path) {
        Ok(()) => path.display().to_string(),
        Err(e) => format!("<not saved: {e}>"),
    };

    let expected = Image::load_png(reference).map_err(|e| {
        format!(
            "could not load reference image: {e}\nactual: {}\nrun with VIDE_UPDATE_SNAPSHOTS=1 to create it",
            save(actual, &actual_path)
        )
    })?;
    let comparison = compare(actual, &expected, tolerance);
    if comparison.matches() {
        return Ok(());
    }
    let mut message = format!(
        "image does not match {}: {comparison}\nactual: {}",
        reference.display(),
        save(actual, &actual_path)
    );
    if let Some(diff) = comparison.diff() {
        let path = save(diff, &output.join(format!("{stem}.diff.png")));
        message.push_str(&format!("\ndiff: {path}"));
    }
    Err(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mismatch_writes_output() {
        let dir = std::env::temp_dir().join(format!("vide-test-{}", std::process::id()));
        let reference = dir.join("ref.png");
        let out = dir.join("out");
        let size = PhysicalSize::new(2, 2);
        let black = Image::from_rgba(size, [0, 0, 0, 255].repeat(4)).unwrap();
        let white = Image::from_rgba(size, vec![255; 16]).unwrap();

        assert!(check_reference(&black, &reference, Tolerance::EXACT, &out).is_err());
        black.save_png(&reference).unwrap();
        assert!(check_reference(&black, &reference, Tolerance::EXACT, &out).is_ok());
        assert!(check_reference(&white, &reference, Tolerance::EXACT, &out).is_err());
        assert_eq!(Image::load_png(out.join("ref.actual.png")).unwrap(), white);
        assert!(out.join("ref.diff.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
