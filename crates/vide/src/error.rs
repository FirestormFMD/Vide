use vide_platform::PlatformError;
use vide_vulkan::VulkanError;

/// A `Result` whose error is [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while running a Vide application.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// [`App::run`](crate::App::run) was called without any window.
    #[error("the app has no windows; add one with App::window")]
    NoWindows,
    /// A [`WindowOptions`](crate::WindowOptions) value is invalid.
    #[error("invalid window options: {0}")]
    InvalidWindow(String),
    /// A font added with [`App::font`](crate::App::font) could not be loaded.
    #[error("invalid font: {0}")]
    Font(String),
    /// The window system failed.
    #[error("{0}")]
    Platform(String),
    /// This system has no usable Vulkan 1.3 support.
    #[error("{reason}. {hint}")]
    GraphicsUnsupported {
        /// What is missing.
        reason: String,
        /// Platform-specific advice on how to fix it.
        hint: String,
    },
    /// The GPU was reset or removed while the app was running.
    #[error("the GPU device was lost")]
    DeviceLost,
    /// Any other rendering failure.
    #[error("rendering failed: {0}")]
    Render(String),
}

impl From<PlatformError> for Error {
    fn from(e: PlatformError) -> Self {
        Self::Platform(e.to_string())
    }
}

impl From<VulkanError> for Error {
    fn from(e: VulkanError) -> Self {
        match e {
            VulkanError::DeviceLost => Self::DeviceLost,
            e if e.is_unsupported() => Self::GraphicsUnsupported {
                reason: e.to_string(),
                hint: vide_platform::graphics_driver_hint().into(),
            },
            e => Self::Render(e.to_string()),
        }
    }
}
