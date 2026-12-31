//! Command recording shared by window and offscreen targets.

use ash::vk;
use vide_scene::{DisplayList, PhysicalSize};

use crate::device::Gpu;
use crate::quads::FrameResources;
use crate::{VkContext, VulkanError};

pub(crate) const COLOR_RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

/// One side of a layout transition.
#[derive(Clone, Copy)]
pub(crate) struct State {
    pub layout: vk::ImageLayout,
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

pub(crate) const ATTACHMENT: State = State {
    layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
    // Blending reads the attachment as well.
    access: vk::AccessFlags2::from_raw(
        vk::AccessFlags2::COLOR_ATTACHMENT_WRITE.as_raw()
            | vk::AccessFlags2::COLOR_ATTACHMENT_READ.as_raw(),
    ),
};

pub(crate) fn begin(gpu: &Gpu, commands: vk::CommandBuffer) -> Result<(), VulkanError> {
    let info =
        vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
    // SAFETY: Callers have waited for any earlier submission of `commands`.
    // Beginning implicitly resets buffers from a resettable pool.
    unsafe { gpu.raw.begin_command_buffer(commands, &info) }.ctx("vkBeginCommandBuffer")?;
    // Freed buffers and images return their memory to the allocator, so a
    // new resource may occupy memory that earlier submissions touched.
    let stages = vk::PipelineStageFlags2::COPY
        | vk::PipelineStageFlags2::VERTEX_ATTRIBUTE_INPUT
        | vk::PipelineStageFlags2::INDEX_INPUT
        | vk::PipelineStageFlags2::VERTEX_SHADER
        | vk::PipelineStageFlags2::FRAGMENT_SHADER
        | vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT
        | vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
        | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
    let barriers = [vk::MemoryBarrier2::default()
        .src_stage_mask(stages)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(stages)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
    let dependency = vk::DependencyInfo::default().memory_barriers(&barriers);
    // SAFETY: `commands` was just begun and is outside a render pass.
    unsafe { gpu.raw.cmd_pipeline_barrier2(commands, &dependency) };
    Ok(())
}

pub(crate) fn end(gpu: &Gpu, commands: vk::CommandBuffer) -> Result<(), VulkanError> {
    // SAFETY: `commands` is in the recording state.
    unsafe { gpu.raw.end_command_buffer(commands) }.ctx("vkEndCommandBuffer")
}

pub(crate) fn transition(
    gpu: &Gpu,
    commands: vk::CommandBuffer,
    image: vk::Image,
    from: State,
    to: State,
) {
    let barriers = [vk::ImageMemoryBarrier2::default()
        .src_stage_mask(from.stage)
        .src_access_mask(from.access)
        .dst_stage_mask(to.stage)
        .dst_access_mask(to.access)
        .old_layout(from.layout)
        .new_layout(to.layout)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(COLOR_RANGE)];
    let dependency = vk::DependencyInfo::default().image_memory_barriers(&barriers);
    // SAFETY: `commands` is recording outside a render pass and `image` is a
    // live single-layer color image.
    unsafe { gpu.raw.cmd_pipeline_barrier2(commands, &dependency) };
}

/// Records `list` into `view`, which must be in the attachment layout.
///
/// `srgb_target` is set only when a surface offers nothing but sRGB formats.
pub(crate) fn draw(
    gpu: &Gpu,
    commands: vk::CommandBuffer,
    view: vk::ImageView,
    size: PhysicalSize,
    list: &DisplayList,
    srgb_target: bool,
    frame: &FrameResources,
) {
    let mut color = list.background().to_premultiplied_f32();
    if srgb_target {
        for channel in &mut color[..3] {
            *channel = srgb_to_linear(*channel);
        }
    }
    let attachments = [vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue {
            color: vk::ClearColorValue { float32: color },
        })];
    let info = vk::RenderingInfo::default()
        .render_area(vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: vk::Extent2D {
                width: size.width,
                height: size.height,
            },
        })
        .layer_count(1)
        .color_attachments(&attachments);
    // SAFETY: Dynamic rendering is enabled, `commands` is recording, and
    // `view` covers at least `size`.
    unsafe {
        gpu.raw.cmd_begin_rendering(commands, &info);
        frame.draw(commands, size, srgb_target);
        gpu.raw.cmd_end_rendering(commands);
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
