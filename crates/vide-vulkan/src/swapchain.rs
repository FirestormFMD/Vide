use std::fmt;
use std::rc::Rc;

use ash::{khr, vk};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use vide_platform::Window;
use vide_scene::{DisplayList, PhysicalSize};

use crate::compose::Compositor;
use crate::device::Gpu;
use crate::instance::Instance;
use crate::quads::{FrameResources, Shared};
use crate::render::{self, ATTACHMENT, State};
use crate::resources::create_view;
use crate::{FRAMES_IN_FLIGHT, VkContext, VulkanError};

/// What happened when a frame was requested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStatus {
    /// The frame was presented.
    Presented,
    /// The swapchain was out of date. Request another redraw.
    Retry,
    /// The window has no drawable area, for example while minimized. Wait
    /// for a resize.
    Hidden,
}

pub(crate) struct Surface {
    pub handle: vk::SurfaceKHR,
    loader: khr::surface::Instance,
    // Dropped after `handle` is destroyed, keeping the native window alive.
    pub window: Window,
    _instance: Rc<Instance>,
}

impl Surface {
    pub fn new(instance: Rc<Instance>, window: Window) -> Result<Self, VulkanError> {
        let loader = instance
            .surface
            .clone()
            .ok_or_else(|| VulkanError::Surface("the renderer was created headless".into()))?;
        let display = window
            .display_handle()
            .map_err(|e| VulkanError::Surface(e.to_string()))?;
        let handle = window
            .window_handle()
            .map_err(|e| VulkanError::Surface(e.to_string()))?;
        // SAFETY: Both handles come from the same live window, which `Surface`
        // keeps alive until the surface is destroyed. The instance enabled
        // the surface extensions for this display.
        let handle = unsafe {
            ash_window::create_surface(
                &instance.entry,
                &instance.raw,
                display.as_raw(),
                handle.as_raw(),
                None,
            )
        }
        .ctx("vkCreate*SurfaceKHR")?;
        Ok(Self {
            handle,
            loader,
            window,
            _instance: instance,
        })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: Any swapchain on this surface was destroyed before it.
        unsafe { self.loader.destroy_surface(self.handle, None) };
    }
}

struct Frame {
    commands: vk::CommandBuffer,
    acquired: vk::Semaphore,
    submitted: u64,
    resources: Option<FrameResources>,
    compositor: Option<Compositor>,
}

struct SwapImage {
    image: vk::Image,
    view: vk::ImageView,
    // Per image, because presentation gives no signal for when it is free.
    rendered: vk::Semaphore,
}

struct Swapchain {
    handle: vk::SwapchainKHR,
    size: PhysicalSize,
    srgb: bool,
    format: vk::Format,
    images: Vec<SwapImage>,
    transparent: bool,
}

/// A swapchain that presents frames to one window.
///
/// Create one with [`Renderer::create_window_target`](crate::Renderer::create_window_target).
pub struct WindowTarget {
    swapchain: Option<Swapchain>,
    frames: Vec<Frame>,
    next_frame: usize,
    requested: PhysicalSize,
    stale: bool,
    loader: khr::swapchain::Device,
    surface: Surface,
    shared: Rc<Shared>,
    gpu: Rc<Gpu>,
}

impl fmt::Debug for WindowTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowTarget")
            .field("size", &self.size())
            .finish_non_exhaustive()
    }
}

fn create_semaphore(gpu: &Gpu) -> Result<vk::Semaphore, VulkanError> {
    // SAFETY: The device is alive.
    unsafe {
        gpu.raw
            .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
    }
    .ctx("vkCreateSemaphore")
}

impl WindowTarget {
    pub(crate) fn new(shared: Rc<Shared>, window: Window) -> Result<Self, VulkanError> {
        let gpu = shared.gpu.clone();
        let loader = gpu
            .swapchain
            .clone()
            .ok_or_else(|| VulkanError::Surface("the renderer was created headless".into()))?;
        let surface = Surface::new(gpu.instance.clone(), window)?;
        // SAFETY: Device and surface belong to the same instance.
        let supported = unsafe {
            surface.loader.get_physical_device_surface_support(
                gpu.physical,
                gpu.queue_family,
                surface.handle,
            )
        }
        .ctx("vkGetPhysicalDeviceSurfaceSupportKHR")?;
        if !supported {
            return Err(VulkanError::Surface(
                "the selected GPU cannot present to this window".into(),
            ));
        }

        let commands = gpu.allocate_commands(FRAMES_IN_FLIGHT as u32)?;
        let mut target = Self {
            swapchain: None,
            frames: commands
                .into_iter()
                .map(|commands| Frame {
                    commands,
                    acquired: vk::Semaphore::null(),
                    submitted: 0,
                    resources: None,
                    compositor: None,
                })
                .collect(),
            next_frame: 0,
            requested: surface.window.inner_size(),
            stale: true,
            loader,
            surface,
            shared,
            gpu,
        };
        for frame in &mut target.frames {
            frame.acquired = create_semaphore(&target.gpu)?;
            frame.resources = Some(FrameResources::new(&target.shared)?);
            frame.compositor = Some(Compositor::new(target.shared.clone())?);
        }
        target.rebuild()?;
        Ok(target)
    }

    /// Returns the size of the current swapchain, or zero while hidden.
    pub fn size(&self) -> PhysicalSize {
        self.swapchain.as_ref().map(|s| s.size).unwrap_or_default()
    }

    /// Records a new window size. The swapchain is rebuilt on the next frame.
    pub fn resize(&mut self, size: PhysicalSize) {
        if size != self.requested {
            self.requested = size;
            self.stale = true;
        }
    }

    /// Renders `list` and presents it.
    ///
    /// # Errors
    ///
    /// Fails on device loss or another unrecoverable Vulkan error.
    pub fn render(&mut self, list: &DisplayList) -> Result<FrameStatus, VulkanError> {
        if self.requested.is_empty() {
            return Ok(FrameStatus::Hidden);
        }
        if self.stale || self.swapchain.is_none() {
            self.rebuild()?;
        }
        let Some(swapchain) = &self.swapchain else {
            return Ok(FrameStatus::Hidden);
        };

        let frame = &mut self.frames[self.next_frame];
        self.gpu.wait(frame.submitted)?;
        let Some(resources) = frame.resources.as_mut() else {
            return Ok(FrameStatus::Hidden);
        };
        let Some(compositor) = frame.compositor.as_mut() else {
            return Ok(FrameStatus::Hidden);
        };
        // Prepare before acquiring, so a failure leaves no image acquired.
        resources.refresh_viewports(list)?;
        compositor.prepare(list, swapchain.size, resources, true)?;

        // SAFETY: The swapchain is alive and `acquired` is unsignaled because
        // this frame slot's previous submission has completed.
        let acquired = unsafe {
            self.loader.acquire_next_image(
                swapchain.handle,
                u64::MAX,
                frame.acquired,
                vk::Fence::null(),
            )
        };
        let (index, suboptimal) = match acquired {
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.stale = true;
                return Ok(FrameStatus::Retry);
            }
            other => other.ctx("vkAcquireNextImageKHR")?,
        };
        let image = &swapchain.images[index as usize];
        let cmd = frame.commands;

        let discard = State {
            layout: vk::ImageLayout::UNDEFINED,
            // Matches the stage at which the acquire semaphore is awaited.
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::NONE,
        };
        let present = State {
            layout: vk::ImageLayout::PRESENT_SRC_KHR,
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::NONE,
        };
        render::begin(&self.gpu, cmd)?;
        resources.record_uploads(cmd);
        let Some((compose_image, compose_view)) = compositor.compose_image() else {
            return Err(VulkanError::Allocation(
                "the compose image is missing".into(),
            ));
        };
        compositor.draw(
            cmd,
            compose_image,
            compose_view,
            swapchain.size,
            list.background(),
        )?;
        render::transition(&self.gpu, cmd, image.image, discard, ATTACHMENT);
        compositor.present(
            cmd,
            image.view,
            swapchain.size,
            swapchain.format,
            swapchain.srgb,
        )?;
        render::transition(&self.gpu, cmd, image.image, ATTACHMENT, present);
        frame.submitted = render::end(&self.gpu, cmd)
            .and_then(|()| {
                self.gpu
                    .submit(cmd, Some(frame.acquired), Some(image.rendered))
            })
            .inspect_err(|_| resources.abandon())?;
        self.next_frame = (self.next_frame + 1) % self.frames.len();

        let waits = [image.rendered];
        let swapchains = [swapchain.handle];
        let indices = [index];
        let info = vk::PresentInfoKHR::default()
            .wait_semaphores(&waits)
            .swapchains(&swapchains)
            .image_indices(&indices);
        self.surface.window.pre_present_notify();
        // SAFETY: `index` was acquired from this swapchain and its rendering
        // signals `rendered`. Queue access is confined to this thread.
        let presented = unsafe { self.loader.queue_present(self.gpu.queue, &info) };
        match presented {
            Ok(present_suboptimal) => {
                if suboptimal || present_suboptimal {
                    self.stale = self.extent_changed()?;
                }
                Ok(FrameStatus::Presented)
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.stale = true;
                Ok(FrameStatus::Retry)
            }
            Err(e) => Err(e).ctx("vkQueuePresentKHR"),
        }
    }

    fn capabilities(&self) -> Result<vk::SurfaceCapabilitiesKHR, VulkanError> {
        // SAFETY: Device and surface belong to the same instance.
        unsafe {
            self.surface
                .loader
                .get_physical_device_surface_capabilities(self.gpu.physical, self.surface.handle)
        }
        .ctx("vkGetPhysicalDeviceSurfaceCapabilitiesKHR")
    }

    /// Returns `true` when the swapchain composites with transparency.
    pub fn transparent(&self) -> bool {
        self.swapchain
            .as_ref()
            .is_some_and(|swapchain| swapchain.transparent)
    }

    /// Some drivers report every frame as suboptimal, so only rebuild when
    /// the size really changed.
    fn extent_changed(&self) -> Result<bool, VulkanError> {
        Ok(choose_extent(&self.capabilities()?, self.requested) != self.size())
    }

    fn rebuild(&mut self) -> Result<(), VulkanError> {
        self.stale = false;
        if self.requested.is_empty() {
            return Ok(());
        }
        let caps = self.capabilities()?;
        let size = choose_extent(&caps, self.requested);
        if size.is_empty() {
            self.destroy_swapchain();
            return Ok(());
        }

        // SAFETY: Device and surface belong to the same instance.
        let formats = unsafe {
            self.surface
                .loader
                .get_physical_device_surface_formats(self.gpu.physical, self.surface.handle)
        }
        .ctx("vkGetPhysicalDeviceSurfaceFormatsKHR")?;
        let (format, srgb) = choose_format(&formats)
            .ok_or_else(|| VulkanError::Surface("the surface offers no formats".into()))?;

        let mut count = caps.min_image_count + 1;
        if caps.max_image_count > 0 {
            count = count.min(caps.max_image_count);
        }
        let transform = if caps
            .supported_transforms
            .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
        {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            caps.current_transform
        };
        let alpha = composite_alpha(
            caps.supported_composite_alpha,
            self.surface.window.is_transparent(),
        );

        self.shared.pipeline(vk::Format::R8G8B8A8_UNORM)?;
        self.gpu.wait_idle()?;
        let old = self.swapchain.take();
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface.handle)
            .min_image_count(count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(vk::Extent2D {
                width: size.width,
                height: size.height,
            })
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(transform)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old.as_ref().map_or(vk::SwapchainKHR::null(), |s| s.handle));
        // SAFETY: All parameters come from the surface's reported
        // capabilities, and the device is idle.
        let created = unsafe { self.loader.create_swapchain(&info, None) };
        // The old swapchain is retired even if creation failed.
        if let Some(old) = old {
            self.release(old);
        }
        let handle = created.ctx("vkCreateSwapchainKHR")?;

        let swapchain = self.swapchain.insert(Swapchain {
            handle,
            size,
            srgb,
            format: format.format,
            images: Vec::new(),
            transparent: alpha != vk::CompositeAlphaFlagsKHR::OPAQUE
                && alpha != vk::CompositeAlphaFlagsKHR::INHERIT,
        });
        // SAFETY: `handle` was just created.
        let images =
            unsafe { self.loader.get_swapchain_images(handle) }.ctx("vkGetSwapchainImagesKHR")?;
        for image in images {
            let view = create_view(&self.gpu, image, format.format)?;
            swapchain.images.push(SwapImage {
                image,
                view,
                rendered: vk::Semaphore::null(),
            });
            if let Some(last) = swapchain.images.last_mut() {
                last.rendered = create_semaphore(&self.gpu)?;
            }
        }
        tracing::debug!(width = size.width, height = size.height, "swapchain ready");
        Ok(())
    }

    fn destroy_swapchain(&mut self) {
        if let Some(swapchain) = self.swapchain.take() {
            let _ = self.gpu.wait_idle();
            self.release(swapchain);
        }
    }

    fn release(&self, swapchain: Swapchain) {
        // SAFETY: Callers idle the device first, so none of these objects
        // are in use.
        unsafe {
            for image in swapchain.images {
                self.gpu.raw.destroy_image_view(image.view, None);
                self.gpu.raw.destroy_semaphore(image.rendered, None);
            }
            self.loader.destroy_swapchain(swapchain.handle, None);
        }
    }
}

impl Drop for WindowTarget {
    fn drop(&mut self) {
        let _ = self.gpu.wait_idle();
        if let Some(swapchain) = self.swapchain.take() {
            self.release(swapchain);
        }
        let commands: Vec<_> = self.frames.iter().map(|f| f.commands).collect();
        self.gpu.free_commands(&commands);
        for frame in &self.frames {
            // SAFETY: The device is idle.
            unsafe { self.gpu.raw.destroy_semaphore(frame.acquired, None) };
        }
    }
}

fn composite_alpha(
    supported: vk::CompositeAlphaFlagsKHR,
    transparent: bool,
) -> vk::CompositeAlphaFlagsKHR {
    let order = if transparent {
        [
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
            vk::CompositeAlphaFlagsKHR::OPAQUE,
        ]
    } else {
        [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::INHERIT,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
        ]
    };
    order
        .into_iter()
        .find(|mode| supported.contains(*mode))
        .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE)
}

fn choose_extent(caps: &vk::SurfaceCapabilitiesKHR, requested: PhysicalSize) -> PhysicalSize {
    if caps.current_extent.width != u32::MAX {
        return PhysicalSize::new(caps.current_extent.width, caps.current_extent.height);
    }
    let fit = |value: u32, min: u32, max: u32| value.max(min).min(max);
    PhysicalSize::new(
        fit(
            requested.width,
            caps.min_image_extent.width,
            caps.max_image_extent.width,
        ),
        fit(
            requested.height,
            caps.min_image_extent.height,
            caps.max_image_extent.height,
        ),
    )
}

/// Prefers an 8-bit UNORM format so that blending happens in sRGB-encoded
/// space. The flag reports that only an sRGB format was available.
fn choose_format(formats: &[vk::SurfaceFormatKHR]) -> Option<(vk::SurfaceFormatKHR, bool)> {
    let find = |wanted: &[vk::Format]| {
        wanted.iter().find_map(|w| {
            formats
                .iter()
                .find(|f| f.format == *w && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR)
                .copied()
        })
    };
    find(&[vk::Format::B8G8R8A8_UNORM, vk::Format::R8G8B8A8_UNORM])
        .map(|f| (f, false))
        .or_else(|| {
            find(&[vk::Format::B8G8R8A8_SRGB, vk::Format::R8G8B8A8_SRGB]).map(|f| (f, true))
        })
        .or_else(|| formats.first().map(|f| (*f, false)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(format: vk::Format) -> vk::SurfaceFormatKHR {
        vk::SurfaceFormatKHR {
            format,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
        }
    }

    #[test]
    fn prefers_unorm() {
        let list = [
            format(vk::Format::B8G8R8A8_SRGB),
            format(vk::Format::R8G8B8A8_UNORM),
        ];
        assert_eq!(choose_format(&list), Some((list[1], false)));
        assert_eq!(choose_format(&list[..1]), Some((list[0], true)));
        assert_eq!(choose_format(&[]), None);
    }

    #[test]
    fn extent_follows_surface_or_clamps() {
        let mut caps = vk::SurfaceCapabilitiesKHR {
            current_extent: vk::Extent2D {
                width: 100,
                height: 50,
            },
            min_image_extent: vk::Extent2D {
                width: 1,
                height: 1,
            },
            max_image_extent: vk::Extent2D {
                width: 1000,
                height: 1000,
            },
            ..Default::default()
        };
        let wanted = PhysicalSize::new(2000, 300);
        assert_eq!(choose_extent(&caps, wanted), PhysicalSize::new(100, 50));
        caps.current_extent.width = u32::MAX;
        assert_eq!(choose_extent(&caps, wanted), PhysicalSize::new(1000, 300));
    }
}
