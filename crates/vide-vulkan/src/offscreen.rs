use std::fmt;
use std::rc::Rc;

use ash::vk;
use vide_scene::{DisplayList, PhysicalSize};

use crate::VulkanError;
use crate::device::Gpu;
use crate::quads::{FrameResources, Shared};
use crate::render::{self, ATTACHMENT, State};
use crate::resources::{Buffer, Image};

const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

/// A render target in GPU memory whose pixels can be read back.
///
/// Create one with [`Renderer::create_offscreen_target`](crate::Renderer::create_offscreen_target).
pub struct OffscreenTarget {
    size: PhysicalSize,
    image: Image,
    readback: Buffer,
    frame: FrameResources,
    commands: vk::CommandBuffer,
    submitted: u64,
    gpu: Rc<Gpu>,
}

impl fmt::Debug for OffscreenTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OffscreenTarget")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl OffscreenTarget {
    pub(crate) fn new(shared: Rc<Shared>, size: PhysicalSize) -> Result<Self, VulkanError> {
        let gpu = shared.gpu.clone();
        let max = gpu.info.max_texture_size;
        let invalid = VulkanError::InvalidSize { size, max };
        if size.is_empty() || size.width > max || size.height > max {
            return Err(invalid);
        }
        let len = usize::try_from(size.area() * 4).map_err(|_| invalid)?;
        let image = Image::new(
            &gpu,
            size,
            FORMAT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        let readback = Buffer::readback(&gpu, len)?;
        let frame = FrameResources::new(&shared)?;
        let commands = gpu.allocate_commands(1)?[0];
        Ok(Self {
            size,
            image,
            readback,
            frame,
            commands,
            submitted: 0,
            gpu,
        })
    }

    /// Returns the target's size in pixels.
    pub fn size(&self) -> PhysicalSize {
        self.size
    }

    /// Renders `list` and returns the pixels.
    ///
    /// The result holds four bytes per pixel (RGBA8, sRGB-encoded,
    /// premultiplied alpha), row by row from the top left.
    ///
    /// # Errors
    ///
    /// Fails if recording or submitting GPU work fails.
    pub fn render(&mut self, list: &DisplayList) -> Result<Vec<u8>, VulkanError> {
        let gpu = &*self.gpu;
        let cmd = self.commands;
        gpu.wait(self.submitted)?;
        self.frame.prepare(list, self.size, FORMAT)?;
        render::begin(gpu, cmd)?;
        self.frame.record_uploads(cmd);

        // The previous contents are discarded, but the previous copy must
        // finish before the image is overwritten.
        let discard = State {
            layout: vk::ImageLayout::UNDEFINED,
            stage: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::NONE,
        };
        let copy_src = State {
            layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            stage: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::TRANSFER_READ,
        };
        render::transition(gpu, cmd, self.image.handle, discard, ATTACHMENT);
        render::draw(
            gpu,
            cmd,
            self.image.view,
            self.size,
            list,
            false,
            &self.frame,
        );
        render::transition(gpu, cmd, self.image.handle, ATTACHMENT, copy_src);

        let region = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width: self.size.width,
                height: self.size.height,
                depth: 1,
            });
        // The readback memory may have been written by an earlier copy, even
        // one from a since-freed buffer that occupied the same range.
        let before_copy = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
        let reuse = vk::DependencyInfo::default().memory_barriers(&before_copy);
        let to_host = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        let dependency = vk::DependencyInfo::default().memory_barriers(&to_host);
        // SAFETY: `cmd` is recording, the image is in the transfer layout,
        // and the buffer holds exactly `width * height * 4` bytes.
        unsafe {
            gpu.raw.cmd_pipeline_barrier2(cmd, &reuse);
            gpu.raw.cmd_copy_image_to_buffer(
                cmd,
                self.image.handle,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.readback.handle,
                &[region],
            );
            gpu.raw.cmd_pipeline_barrier2(cmd, &dependency);
        }

        self.submitted = render::end(gpu, cmd)
            .and_then(|()| gpu.submit(cmd, None, None))
            .inspect_err(|_| self.frame.abandon())?;
        gpu.wait(self.submitted)?;
        self.readback.read()
    }
}

impl Drop for OffscreenTarget {
    fn drop(&mut self) {
        let _ = self.gpu.wait(self.submitted);
        self.gpu.free_commands(&[self.commands]);
    }
}
