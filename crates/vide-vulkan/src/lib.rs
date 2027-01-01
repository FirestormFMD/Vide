//! The Vulkan 1.3 renderer behind Vide.
//!
//! This is the only crate in the workspace that calls Vulkan. It exposes a
//! small safe interface: create a [`Renderer`], then draw
//! [`DisplayList`](vide_scene::DisplayList)s into a [`WindowTarget`] or an
//! [`OffscreenTarget`].
//!
//! ```no_run
//! use vide_scene::{Color, DisplayList, PhysicalSize};
//! use vide_vulkan::{Renderer, RendererConfig};
//!
//! # fn main() -> Result<(), vide_vulkan::VulkanError> {
//! let renderer = Renderer::new_headless(&RendererConfig::default())?;
//! let mut target = renderer.create_offscreen_target(PhysicalSize::new(64, 64))?;
//! let pixels = target.render(&DisplayList::new(Color::WHITE))?;
//! assert_eq!(&pixels[..4], &[255, 255, 255, 255]);
//! # Ok(())
//! # }
//! ```
//!
//! A renderer and its targets stay on the thread that created them.

mod adapter;
mod batch;
mod cache;
mod compose;
mod device;
mod instance;
mod offscreen;
mod quads;
mod render;
mod resources;
mod scene3d;
mod swapchain;

use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

use ash::vk;
use vide_platform::Window;
use vide_scene::PhysicalSize;

pub use adapter::{AdapterInfo, AdapterKind, DescriptorIndexing, PowerPreference};
pub use instance::{Validation, ValidationLog};
pub use offscreen::OffscreenTarget;
pub use swapchain::{FrameStatus, WindowTarget};

/// Number of frames the CPU may record ahead of the GPU.
pub const FRAMES_IN_FLIGHT: usize = 2;

/// Errors raised by the renderer.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum VulkanError {
    /// The Vulkan loader library could not be found or loaded.
    #[error("the Vulkan loader could not be loaded ({0})")]
    LoaderUnavailable(String),
    /// The installed Vulkan loader is older than 1.3.
    #[error("Vulkan 1.3 is required, but the installed loader only supports {0}")]
    LoaderTooOld(String),
    /// No GPU meets Vide's requirements. The message lists each GPU and why
    /// it was rejected.
    #[error("no suitable Vulkan 1.3 device was found: {0}")]
    NoSuitableDevice(String),
    /// Validation was required but the Khronos validation layer is missing.
    #[error("Vulkan validation was required, but VK_LAYER_KHRONOS_validation is not installed")]
    ValidationUnavailable,
    /// The window cannot be presented to.
    #[error("cannot present to this window: {0}")]
    Surface(String),
    /// The requested render target size is zero or exceeds device limits.
    #[error("invalid render target size {}x{} (each side must be between 1 and {max})", .size.width, .size.height)]
    InvalidSize {
        /// The requested size.
        size: PhysicalSize,
        /// The largest supported width or height.
        max: u32,
    },
    /// One frame uses more textures than the device can bind at once.
    #[error("a single frame uses more than {0} textures")]
    TooManyTextures(u32),
    /// GPU memory could not be allocated.
    #[error("GPU memory allocation failed: {0}")]
    Allocation(String),
    /// The GPU was reset or removed.
    #[error("the GPU device was lost")]
    DeviceLost,
    /// Any other failed Vulkan call.
    #[error("{call} failed: {reason}")]
    Call {
        /// The Vulkan function that failed.
        call: &'static str,
        /// The driver's error code.
        reason: String,
    },
}

impl VulkanError {
    /// Returns `true` when the error means this system lacks usable Vulkan
    /// support, so installing or updating a driver may help.
    pub fn is_unsupported(&self) -> bool {
        matches!(
            self,
            Self::LoaderUnavailable(_) | Self::LoaderTooOld(_) | Self::NoSuitableDevice(_)
        )
    }
}

pub(crate) trait VkContext<T> {
    fn ctx(self, call: &'static str) -> Result<T, VulkanError>;
}

impl<T> VkContext<T> for Result<T, vk::Result> {
    fn ctx(self, call: &'static str) -> Result<T, VulkanError> {
        self.map_err(|e| match e {
            vk::Result::ERROR_DEVICE_LOST => VulkanError::DeviceLost,
            other => VulkanError::Call {
                call,
                reason: other.to_string(),
            },
        })
    }
}

/// Options for creating a [`Renderer`].
#[derive(Clone, Debug, Default)]
pub struct RendererConfig {
    /// Application name reported to the driver.
    pub app_name: String,
    /// Which GPU to choose when several are suitable.
    pub power_preference: PowerPreference,
    /// Whether to enable the validation layer.
    pub validation: Validation,
    /// Directory in which compiled pipelines are cached between runs.
    ///
    /// `None`, the default, keeps the cache in memory only. Missing,
    /// damaged or outdated cache files are ignored and rewritten.
    pub pipeline_cache_dir: Option<PathBuf>,
}

/// Lists every Vulkan device on the system and whether Vide can use it.
///
/// # Errors
///
/// Fails when the Vulkan loader is missing or older than 1.3.
pub fn enumerate_adapters() -> Result<Vec<AdapterInfo>, VulkanError> {
    let config = RendererConfig {
        validation: Validation::Off,
        ..RendererConfig::default()
    };
    let instance = instance::Instance::new(&config, None)?;
    Ok(adapter::enumerate(&instance, None)?
        .into_iter()
        .map(|candidate| candidate.info)
        .collect())
}

/// A shared handle to one Vulkan instance and device.
///
/// All windows of an application share one renderer.
#[derive(Clone)]
pub struct Renderer {
    shared: Rc<quads::Shared>,
    gpu: Rc<device::Gpu>,
}

impl fmt::Debug for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("adapter", &self.gpu.info.name)
            .finish_non_exhaustive()
    }
}

impl Renderer {
    /// Creates a renderer that can only draw offscreen.
    ///
    /// # Errors
    ///
    /// Fails when Vulkan or a suitable device is unavailable, or when
    /// required validation is missing.
    pub fn new_headless(config: &RendererConfig) -> Result<Self, VulkanError> {
        let instance = Rc::new(instance::Instance::new(config, None)?);
        let gpu = device::Gpu::new(instance, config, None)?;
        Self::from_gpu(gpu, config)
    }

    fn from_gpu(gpu: device::Gpu, config: &RendererConfig) -> Result<Self, VulkanError> {
        let gpu = Rc::new(gpu);
        let shared = quads::Shared::new(gpu.clone(), config.pipeline_cache_dir.as_deref())?;
        Ok(Self {
            shared: Rc::new(shared),
            gpu,
        })
    }

    /// Creates a renderer that can present to `window` and to later windows
    /// on the same display.
    ///
    /// # Errors
    ///
    /// Fails for the same reasons as [`new_headless`](Self::new_headless), or
    /// when the window cannot be presented to.
    pub fn new_for_window(config: &RendererConfig, window: &Window) -> Result<Self, VulkanError> {
        let instance = Rc::new(instance::Instance::new(config, Some(window))?);
        let probe = swapchain::Surface::new(instance.clone(), window.clone())?;
        let gpu = device::Gpu::new(instance, config, Some(probe.handle))?;
        Self::from_gpu(gpu, config)
    }

    /// Describes the device in use.
    pub fn adapter(&self) -> &AdapterInfo {
        &self.gpu.info
    }

    /// Returns the log of validation errors.
    ///
    /// The log outlives the renderer, so errors raised during teardown can
    /// still be inspected.
    pub fn validation_log(&self) -> ValidationLog {
        self.gpu.instance.log.clone()
    }

    /// Creates a swapchain for `window`.
    ///
    /// # Errors
    ///
    /// Fails when the renderer is headless, the device cannot present to the
    /// window, or swapchain creation fails.
    pub fn create_window_target(&self, window: &Window) -> Result<WindowTarget, VulkanError> {
        WindowTarget::new(self.shared.clone(), window.clone())
    }

    /// Creates an offscreen render target of `size` pixels.
    ///
    /// # Errors
    ///
    /// Returns [`VulkanError::InvalidSize`] for an empty or oversized target,
    /// or an error if GPU resources cannot be created.
    pub fn create_offscreen_target(
        &self,
        size: PhysicalSize,
    ) -> Result<OffscreenTarget, VulkanError> {
        OffscreenTarget::new(self.shared.clone(), size)
    }

    /// Returns how many distinct textures one frame can draw.
    pub fn max_textures(&self) -> u32 {
        self.shared.capacity()
    }

    /// Returns the number of textures currently held in GPU memory.
    ///
    /// Textures are uploaded when first drawn and released on the first
    /// frame after their last handle is dropped.
    pub fn resident_textures(&self) -> usize {
        self.shared.resident()
    }

    /// Blocks until all submitted GPU work has finished.
    ///
    /// # Errors
    ///
    /// Fails if the device is lost.
    pub fn wait_idle(&self) -> Result<(), VulkanError> {
        self.gpu.wait_idle()
    }
}
