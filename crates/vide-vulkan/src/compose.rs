//! Offscreen layers, blur and presentation.

use std::rc::Rc;

use ash::vk;
use vide_scene::{Clip, Color, DisplayList, DrawCommand, Layer, PhysicalSize, Rect};

use crate::device::Gpu;
use crate::quads::{FrameResources, Shared};
use crate::render::{self, ATTACHMENT, State};
use crate::resources::Image;
use crate::{VkContext, VulkanError};

const UNORM: vk::Format = vk::Format::R8G8B8A8_UNORM;
const BLUR_VERT: &[u8] = include_bytes!("../shaders/blur.vert.spv");
const BLUR_FRAG: &[u8] = include_bytes!("../shaders/blur.frag.spv");
const COMPOSITE_VERT: &[u8] = include_bytes!("../shaders/composite.vert.spv");
const COMPOSITE_FRAG: &[u8] = include_bytes!("../shaders/composite.frag.spv");
const PRESENT_VERT: &[u8] = include_bytes!("../shaders/present.vert.spv");
const PRESENT_FRAG: &[u8] = include_bytes!("../shaders/present.frag.spv");
const MAX_CLIPS: usize = 4;
const COMPOSITE_PUSH: u32 = 192;

const SAMPLED: State = State {
    layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
};
const TRANSFER_SRC: State = State {
    layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
    stage: vk::PipelineStageFlags2::COPY,
    access: vk::AccessFlags2::TRANSFER_READ,
};
const TRANSFER_DST: State = State {
    layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
    stage: vk::PipelineStageFlags2::COPY,
    access: vk::AccessFlags2::TRANSFER_WRITE,
};
const UNDEFINED: State = State {
    layout: vk::ImageLayout::UNDEFINED,
    stage: vk::PipelineStageFlags2::NONE,
    access: vk::AccessFlags2::NONE,
};

const LAYER_USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw()
        | vk::ImageUsageFlags::SAMPLED.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw()
        | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
);

#[repr(C)]
#[derive(Clone, Copy)]
struct CompositePush {
    rect: [f32; 4],
    radii: [f32; 4],
    viewport: [f32; 2],
    opacity: f32,
    srgb_target: u32,
    clip_count: u32,
    _pad: [u32; 3],
    clip_rect: [[f32; 4]; MAX_CLIPS],
    clip_radii: [[f32; 4]; MAX_CLIPS],
}

struct CompositeDraw<'a> {
    set: vk::DescriptorSet,
    rect: Rect,
    radii: [f32; 4],
    opacity: f32,
    clips: &'a [Clip],
}

/// One offscreen color target that can be sampled.
struct Surface {
    image: Image,
    set: vk::DescriptorSet,
    layout: vk::ImageLayout,
}

/// A render target currently being painted.
struct Target {
    image: vk::Image,
    view: vk::ImageView,
    layout: vk::ImageLayout,
}

enum Item {
    Draw {
        commands: Vec<DrawCommand>,
    },
    Layer {
        layer: Layer,
        clips: Vec<Clip>,
        body: Vec<Item>,
    },
}

/// Pipelines and pooled targets used to composite a display list.
pub(crate) struct Compositor {
    shared: Rc<Shared>,
    sampler: vk::Sampler,
    set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    blur_layout: vk::PipelineLayout,
    composite_layout: vk::PipelineLayout,
    present_layout: vk::PipelineLayout,
    blur: vk::Pipeline,
    composite: vk::Pipeline,
    present: Vec<(vk::Format, vk::Pipeline)>,
    compose: Option<Surface>,
    layers: Vec<Surface>,
    temps: Vec<Surface>,
    resources: Vec<FrameResources>,
    size: PhysicalSize,
    prepared: Vec<Item>,
    scale: f32,
}

impl Compositor {
    pub fn new(shared: Rc<Shared>) -> Result<Self, VulkanError> {
        let gpu = &shared.gpu;
        let sampler_info = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR)
            .min_filter(vk::Filter::LINEAR)
            .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .max_lod(0.0);
        // SAFETY: The device is alive and the info is valid.
        let sampler =
            unsafe { gpu.raw.create_sampler(&sampler_info, None) }.ctx("vkCreateSampler")?;
        let binding = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)];
        let set_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding);
        // SAFETY: The create info is valid.
        let set_layout = unsafe { gpu.raw.create_descriptor_set_layout(&set_info, None) }
            .ctx("vkCreateDescriptorSetLayout")?;
        let pool_sizes = [vk::DescriptorPoolSize {
            ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            descriptor_count: 32,
        }];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(32)
            .pool_sizes(&pool_sizes);
        // SAFETY: The create info is valid.
        let pool = unsafe { gpu.raw.create_descriptor_pool(&pool_info, None) }
            .ctx("vkCreateDescriptorPool")?;

        let blur_layout = pipeline_layout(gpu, set_layout, 20, vk::ShaderStageFlags::FRAGMENT)?;
        let composite_layout = pipeline_layout(
            gpu,
            set_layout,
            COMPOSITE_PUSH,
            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
        )?;
        let present_layout = pipeline_layout(gpu, set_layout, 4, vk::ShaderStageFlags::FRAGMENT)?;
        let blur = graphics_pipeline(gpu, blur_layout, BLUR_VERT, BLUR_FRAG, UNORM, false, false)?;
        let composite = graphics_pipeline(
            gpu,
            composite_layout,
            COMPOSITE_VERT,
            COMPOSITE_FRAG,
            UNORM,
            true,
            true,
        )?;
        Ok(Self {
            shared,
            sampler,
            set_layout,
            pool,
            blur_layout,
            composite_layout,
            present_layout,
            blur,
            composite,
            present: Vec::new(),
            compose: None,
            layers: Vec::new(),
            temps: Vec::new(),
            resources: Vec::new(),
            size: PhysicalSize::new(0, 0),
            prepared: Vec::new(),
            scale: 1.0,
        })
    }

    /// Offscreen image used when the swapchain cannot be sampled.
    pub fn compose_image(&self) -> Option<(vk::Image, vk::ImageView)> {
        self.compose
            .as_ref()
            .map(|s| (s.image.handle, s.image.view))
    }

    /// Builds GPU data for `list` at `size`.
    pub fn prepare(
        &mut self,
        list: &DisplayList,
        size: PhysicalSize,
        primary: &mut FrameResources,
        need_compose: bool,
    ) -> Result<(), VulkanError> {
        self.ensure_size(size, need_compose)?;
        primary.begin_frame(list)?;
        primary.stage_uploads()?;
        let (items, _) = parse(list.commands(), 0, &[])?;
        let mut next = 0usize;
        self.prepare_items(&items, list.scale(), size, &mut next)?;
        self.prepared = items;
        self.scale = list.scale();
        Ok(())
    }

    /// Draws the prepared list into `image`.
    ///
    /// Offscreen targets must already be in the attachment layout. The
    /// compose image is transitioned from its tracked layout.
    pub fn draw(
        &mut self,
        cmd: vk::CommandBuffer,
        image: vk::Image,
        view: vk::ImageView,
        size: PhysicalSize,
        background: Color,
    ) -> Result<(), VulkanError> {
        let items = std::mem::take(&mut self.prepared);
        let drawing_compose = self
            .compose
            .as_ref()
            .is_some_and(|surface| surface.image.handle == image);
        let mut target = Target {
            image,
            view,
            layout: if drawing_compose {
                self.compose
                    .as_ref()
                    .map(|surface| surface.layout)
                    .unwrap_or(vk::ImageLayout::UNDEFINED)
            } else {
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
            },
        };
        self.to_attachment(cmd, &mut target);
        self.begin_target(cmd, &target, size, background, true);
        // SAFETY: The clear pass was just begun on `cmd`.
        unsafe { self.shared.gpu.raw.cmd_end_rendering(cmd) };
        let mut next = 0usize;
        let mut stack = Vec::new();
        self.paint_items_at(
            cmd,
            &mut target,
            None,
            size,
            &items,
            &mut next,
            0,
            &mut stack,
        )?;
        self.to_attachment(cmd, &mut target);
        if drawing_compose && let Some(compose) = self.compose.as_mut() {
            compose.layout = target.layout;
        }
        Ok(())
    }

    /// Copies the compose image onto a presentable target.
    pub fn present(
        &mut self,
        cmd: vk::CommandBuffer,
        dest_view: vk::ImageView,
        size: PhysicalSize,
        format: vk::Format,
        srgb: bool,
    ) -> Result<(), VulkanError> {
        let pipeline = self.present_pipeline(format)?;
        let Some(compose) = self.compose.as_mut() else {
            return Err(VulkanError::Allocation(
                "the compose image is missing".into(),
            ));
        };
        transition_surface(&self.shared.gpu, cmd, compose, SAMPLED);
        let source = compose.set;
        let dest = Target {
            image: vk::Image::null(),
            view: dest_view,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        };
        self.begin_target(cmd, &dest, size, Color::BLACK, true);
        let gpu = &self.shared.gpu;
        let mut push = [0u8; 4];
        push.copy_from_slice(&u32::from(srgb).to_ne_bytes());
        set_viewport(gpu, cmd, size);
        // SAFETY: `cmd` is inside a render pass, the pipeline and set match,
        // and the source image is in the sampled layout.
        unsafe {
            gpu.raw
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipeline);
            gpu.raw.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.present_layout,
                0,
                &[source],
                &[],
            );
            gpu.raw.cmd_push_constants(
                cmd,
                self.present_layout,
                vk::ShaderStageFlags::FRAGMENT,
                0,
                &push,
            );
            gpu.raw.cmd_draw(cmd, 3, 1, 0, 0);
            gpu.raw.cmd_end_rendering(cmd);
        }
        Ok(())
    }

    fn ensure_size(&mut self, size: PhysicalSize, need_compose: bool) -> Result<(), VulkanError> {
        if self.size != size {
            self.layers.clear();
            self.temps.clear();
            self.compose = None;
            self.size = size;
        }
        if need_compose && self.compose.is_none() {
            self.compose = Some(self.make_surface()?);
        }
        while self.temps.len() < 3 {
            let surface = self.make_surface()?;
            self.temps.push(surface);
        }
        Ok(())
    }

    fn make_surface(&mut self) -> Result<Surface, VulkanError> {
        let gpu = &self.shared.gpu;
        let image = Image::new(gpu, self.size, UNORM, LAYER_USAGE)?;
        let layouts = [self.set_layout];
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.pool)
            .set_layouts(&layouts);
        // SAFETY: The pool and layout are alive and sized for these surfaces.
        let set =
            unsafe { gpu.raw.allocate_descriptor_sets(&info) }.ctx("vkAllocateDescriptorSets")?[0];
        let image_info = [vk::DescriptorImageInfo::default()
            .sampler(self.sampler)
            .image_view(image.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let write = vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .image_info(&image_info);
        // SAFETY: The set was just allocated and the image is alive.
        unsafe { gpu.raw.update_descriptor_sets(&[write], &[]) };
        Ok(Surface {
            image,
            set,
            layout: vk::ImageLayout::UNDEFINED,
        })
    }

    fn layer_surface(&mut self, depth: usize) -> Result<(), VulkanError> {
        while self.layers.len() <= depth {
            let surface = self.make_surface()?;
            self.layers.push(surface);
        }
        Ok(())
    }

    fn prepare_items(
        &mut self,
        items: &[Item],
        scale: f32,
        size: PhysicalSize,
        next: &mut usize,
    ) -> Result<(), VulkanError> {
        for item in items {
            match item {
                Item::Draw { commands, .. } => {
                    if *next == self.resources.len() {
                        self.resources.push(FrameResources::new(&self.shared)?);
                    }
                    self.resources[*next].prepare_commands(commands, scale, size, UNORM)?;
                    *next += 1;
                }
                Item::Layer { body, .. } => {
                    self.prepare_items(body, scale, size, next)?;
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_items_at(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &mut Target,
        mut root: Option<&mut Target>,
        size: PhysicalSize,
        items: &[Item],
        next: &mut usize,
        depth: usize,
        stack: &mut Vec<usize>,
    ) -> Result<(), VulkanError> {
        for item in items {
            match item {
                Item::Draw { commands, .. } => {
                    let index = *next;
                    *next += 1;
                    if commands.iter().any(is_draw) {
                        self.to_attachment(cmd, target);
                        self.begin_target(cmd, target, size, Color::TRANSPARENT, false);
                        self.resources[index].draw(cmd, size, false);
                        // SAFETY: `cmd` is inside the render pass begun above.
                        unsafe { self.shared.gpu.raw.cmd_end_rendering(cmd) };
                        target.layout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
                    }
                }
                Item::Layer { layer, clips, body } => {
                    self.paint_layer(
                        cmd,
                        target,
                        root.as_deref_mut(),
                        size,
                        layer,
                        clips,
                        body,
                        next,
                        depth,
                        stack,
                    )?;
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_layer(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &mut Target,
        mut root: Option<&mut Target>,
        size: PhysicalSize,
        layer: &Layer,
        clips: &[Clip],
        body: &[Item],
        next: &mut usize,
        depth: usize,
        stack: &mut Vec<usize>,
    ) -> Result<(), VulkanError> {
        let isolated = layer.opacity < 1.0 || layer.blur > 0.0;
        let mut layer_target = if isolated {
            self.layer_surface(depth)?;
            {
                let surface = &mut self.layers[depth];
                transition_surface(&self.shared.gpu, cmd, surface, ATTACHMENT);
            }
            let layer_target = Target {
                image: self.layers[depth].image.handle,
                view: self.layers[depth].image.view,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            };
            self.begin_target(cmd, &layer_target, size, Color::TRANSPARENT, true);
            // SAFETY: The clear pass was just begun on `cmd`.
            unsafe { self.shared.gpu.raw.cmd_end_rendering(cmd) };
            Some(layer_target)
        } else {
            None
        };

        if layer.backdrop_blur > 0.0 {
            self.flatten_backdrop(cmd, target, root.as_deref_mut(), stack, size)?;
            self.blur_from_temp(cmd, size, layer.backdrop_blur)?;
            let rect = physical_rect(layer.rect, self.scale);
            let radii = physical_corners(layer.corners, self.scale);
            let frost = CompositeDraw {
                set: self.temps[0].set,
                rect,
                radii,
                opacity: 1.0,
                clips,
            };
            if let Some(layer_target) = layer_target.as_mut() {
                self.composite(cmd, layer_target, size, frost)?;
            } else {
                self.composite(cmd, target, size, frost)?;
            }
        }

        if let Some(mut layer_target) = layer_target {
            stack.push(depth);
            let body_root = if let Some(root) = root.as_deref_mut() {
                Some(root)
            } else {
                Some(&mut *target)
            };
            self.paint_items_at(
                cmd,
                &mut layer_target,
                body_root,
                size,
                body,
                next,
                depth + 1,
                stack,
            )?;
            stack.pop();
            self.layers[depth].layout = layer_target.layout;
            if layer.blur > 0.0 {
                self.blur_surface(cmd, depth, size, layer.blur)?;
            }
            let source = if layer.blur > 0.0 { 0 } else { usize::MAX };
            if source == usize::MAX {
                transition_surface(&self.shared.gpu, cmd, &mut self.layers[depth], SAMPLED);
            }
            let full = Rect::new(0.0, 0.0, size.width as f32, size.height as f32);
            let set = if source == usize::MAX {
                self.layers[depth].set
            } else {
                self.temps[source].set
            };
            self.composite(
                cmd,
                target,
                size,
                CompositeDraw {
                    set,
                    rect: full,
                    radii: [0.0; 4],
                    opacity: layer.opacity.clamp(0.0, 1.0),
                    clips,
                },
            )?;
        } else {
            self.paint_items_at(cmd, target, root, size, body, next, depth, stack)?;
        }
        Ok(())
    }

    fn flatten_backdrop(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &mut Target,
        root: Option<&mut Target>,
        stack: &[usize],
        size: PhysicalSize,
    ) -> Result<(), VulkanError> {
        let source = if stack.is_empty() {
            target
        } else {
            root.ok_or_else(|| {
                VulkanError::Allocation("a nested backdrop is missing the root target".into())
            })?
        };
        self.to_layout(cmd, source, TRANSFER_SRC);
        {
            let temp = &mut self.temps[0];
            transition_surface(&self.shared.gpu, cmd, temp, TRANSFER_DST);
        }
        copy_image(
            &self.shared.gpu,
            cmd,
            source.image,
            self.temps[0].image.handle,
            size,
        );
        if stack.is_empty() {
            return Ok(());
        }
        transition_surface(&self.shared.gpu, cmd, &mut self.temps[0], ATTACHMENT);
        let mut composed = Target {
            image: self.temps[0].image.handle,
            view: self.temps[0].image.view,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        };
        let full = Rect::new(0.0, 0.0, size.width as f32, size.height as f32);
        for &depth in stack {
            transition_surface(&self.shared.gpu, cmd, &mut self.layers[depth], SAMPLED);
            self.composite(
                cmd,
                &mut composed,
                size,
                CompositeDraw {
                    set: self.layers[depth].set,
                    rect: full,
                    radii: [0.0; 4],
                    opacity: 1.0,
                    clips: &[],
                },
            )?;
        }
        self.temps[0].layout = composed.layout;
        for &depth in stack {
            transition_surface(&self.shared.gpu, cmd, &mut self.layers[depth], ATTACHMENT);
        }
        Ok(())
    }

    fn blur_surface(
        &mut self,
        cmd: vk::CommandBuffer,
        depth: usize,
        size: PhysicalSize,
        blur: f32,
    ) -> Result<(), VulkanError> {
        transition_surface(&self.shared.gpu, cmd, &mut self.layers[depth], TRANSFER_SRC);
        {
            let temp = &mut self.temps[0];
            transition_surface(&self.shared.gpu, cmd, temp, TRANSFER_DST);
        }
        copy_image(
            &self.shared.gpu,
            cmd,
            self.layers[depth].image.handle,
            self.temps[0].image.handle,
            size,
        );
        self.blur_from_temp(cmd, size, blur)
    }

    fn blur_from_temp(
        &mut self,
        cmd: vk::CommandBuffer,
        size: PhysicalSize,
        blur: f32,
    ) -> Result<(), VulkanError> {
        let sigma = (blur * self.scale * 0.5).max(0.5);
        // Horizontal: temp0 -> temp1
        transition_surface(&self.shared.gpu, cmd, &mut self.temps[0], SAMPLED);
        transition_surface(&self.shared.gpu, cmd, &mut self.temps[1], ATTACHMENT);
        self.blur_pass(
            cmd,
            size,
            self.temps[0].set,
            self.temps[1].image.view,
            [1.0, 0.0],
            sigma,
        );
        // Vertical: temp1 -> temp0
        transition_surface(&self.shared.gpu, cmd, &mut self.temps[1], SAMPLED);
        transition_surface(&self.shared.gpu, cmd, &mut self.temps[0], ATTACHMENT);
        self.blur_pass(
            cmd,
            size,
            self.temps[1].set,
            self.temps[0].image.view,
            [0.0, 1.0],
            sigma,
        );
        transition_surface(&self.shared.gpu, cmd, &mut self.temps[0], SAMPLED);
        Ok(())
    }

    fn blur_pass(
        &self,
        cmd: vk::CommandBuffer,
        size: PhysicalSize,
        source: vk::DescriptorSet,
        dest: vk::ImageView,
        direction: [f32; 2],
        sigma: f32,
    ) {
        let target = Target {
            image: vk::Image::null(),
            view: dest,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        };
        self.begin_target(cmd, &target, size, Color::TRANSPARENT, true);
        let gpu = &self.shared.gpu;
        let mut push = [0u8; 20];
        let texel = [1.0 / size.width as f32, 1.0 / size.height as f32];
        push[0..4].copy_from_slice(&texel[0].to_ne_bytes());
        push[4..8].copy_from_slice(&texel[1].to_ne_bytes());
        push[8..12].copy_from_slice(&direction[0].to_ne_bytes());
        push[12..16].copy_from_slice(&direction[1].to_ne_bytes());
        push[16..20].copy_from_slice(&sigma.to_ne_bytes());
        set_viewport(gpu, cmd, size);
        // SAFETY: `cmd` is inside a render pass, the pipeline matches the
        // UNORM target, and `source` refers to a sampled image.
        unsafe {
            gpu.raw
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.blur);
            gpu.raw.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.blur_layout,
                0,
                &[source],
                &[],
            );
            gpu.raw.cmd_push_constants(
                cmd,
                self.blur_layout,
                vk::ShaderStageFlags::FRAGMENT,
                0,
                &push,
            );
            gpu.raw.cmd_draw(cmd, 3, 1, 0, 0);
            gpu.raw.cmd_end_rendering(cmd);
        }
    }

    fn composite(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &mut Target,
        size: PhysicalSize,
        draw: CompositeDraw<'_>,
    ) -> Result<(), VulkanError> {
        self.to_attachment(cmd, target);
        self.begin_target(cmd, target, size, Color::TRANSPARENT, false);
        let gpu = &self.shared.gpu;
        let mut push = CompositePush {
            rect: [draw.rect.x, draw.rect.y, draw.rect.width, draw.rect.height],
            radii: draw.radii,
            viewport: [size.width as f32, size.height as f32],
            opacity: draw.opacity,
            srgb_target: 0,
            clip_count: draw.clips.len().min(MAX_CLIPS) as u32,
            _pad: [0; 3],
            clip_rect: [[0.0; 4]; MAX_CLIPS],
            clip_radii: [[0.0; 4]; MAX_CLIPS],
        };
        for (i, clip) in draw.clips.iter().take(MAX_CLIPS).enumerate() {
            let r = physical_rect(clip.rect, self.scale);
            push.clip_rect[i] = [r.x, r.y, r.width, r.height];
            push.clip_radii[i] = physical_corners(clip.corners, self.scale);
        }
        let bytes = push_bytes(&push);
        set_viewport(gpu, cmd, size);
        // SAFETY: `cmd` is inside a render pass, `bytes` matches the push
        // constant layout, and `draw.set` refers to a sampled image.
        unsafe {
            gpu.raw
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.composite);
            gpu.raw.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.composite_layout,
                0,
                &[draw.set],
                &[],
            );
            gpu.raw.cmd_push_constants(
                cmd,
                self.composite_layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                &bytes,
            );
            gpu.raw.cmd_draw(cmd, 4, 1, 0, 0);
            gpu.raw.cmd_end_rendering(cmd);
        }
        target.layout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
        Ok(())
    }

    fn begin_target(
        &self,
        cmd: vk::CommandBuffer,
        target: &Target,
        size: PhysicalSize,
        clear: Color,
        do_clear: bool,
    ) {
        let color = clear.to_premultiplied_f32();
        let attachments = [vk::RenderingAttachmentInfo::default()
            .image_view(target.view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(if do_clear {
                vk::AttachmentLoadOp::CLEAR
            } else {
                vk::AttachmentLoadOp::LOAD
            })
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
        // SAFETY: Dynamic rendering is enabled, `cmd` is recording, and
        // `target.view` covers `size` in the attachment layout.
        unsafe { self.shared.gpu.raw.cmd_begin_rendering(cmd, &info) };
    }

    fn to_attachment(&self, cmd: vk::CommandBuffer, target: &mut Target) {
        self.to_layout(cmd, target, ATTACHMENT);
    }

    fn to_layout(&self, cmd: vk::CommandBuffer, target: &mut Target, to: State) {
        if target.layout == to.layout {
            return;
        }
        let from = state_for(target.layout);
        render::transition(&self.shared.gpu, cmd, target.image, from, to);
        target.layout = to.layout;
    }

    fn present_pipeline(&mut self, format: vk::Format) -> Result<vk::Pipeline, VulkanError> {
        if let Some((_, pipeline)) = self.present.iter().find(|(f, _)| *f == format) {
            return Ok(*pipeline);
        }
        let pipeline = graphics_pipeline(
            &self.shared.gpu,
            self.present_layout,
            PRESENT_VERT,
            PRESENT_FRAG,
            format,
            false,
            false,
        )?;
        self.present.push((format, pipeline));
        Ok(pipeline)
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        let d = &self.shared.gpu.raw;
        // SAFETY: Owners wait for the device to go idle before dropping the
        // compositor. Surfaces drop their images separately.
        unsafe {
            for (_, pipeline) in self.present.drain(..) {
                d.destroy_pipeline(pipeline, None);
            }
            d.destroy_pipeline(self.blur, None);
            d.destroy_pipeline(self.composite, None);
            d.destroy_pipeline_layout(self.blur_layout, None);
            d.destroy_pipeline_layout(self.composite_layout, None);
            d.destroy_pipeline_layout(self.present_layout, None);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            d.destroy_sampler(self.sampler, None);
        }
    }
}

fn parse(
    commands: &[DrawCommand],
    index: usize,
    clips: &[Clip],
) -> Result<(Vec<Item>, usize), VulkanError> {
    parse_until(commands, index, clips, false)
}

fn parse_until(
    commands: &[DrawCommand],
    mut index: usize,
    clips: &[Clip],
    nested: bool,
) -> Result<(Vec<Item>, usize), VulkanError> {
    let mut items = Vec::new();
    let mut draw = seed_clips(clips);
    let mut stack = clips.to_vec();
    while index < commands.len() {
        match &commands[index] {
            DrawCommand::PopLayer if nested => {
                flush_draw(&mut items, &mut draw, &stack);
                return Ok((items, index + 1));
            }
            DrawCommand::PopLayer => {
                index += 1;
            }
            DrawCommand::PushLayer(layer) => {
                flush_draw(&mut items, &mut draw, &stack);
                index += 1;
                let (body, next) = parse_until(commands, index, &stack, true)?;
                index = next;
                items.push(Item::Layer {
                    layer: *layer,
                    clips: stack.clone(),
                    body,
                });
                draw = seed_clips(&stack);
            }
            DrawCommand::PushClip(clip) => {
                stack.push(*clip);
                draw.push(commands[index].clone());
                index += 1;
            }
            DrawCommand::PopClip => {
                stack.pop();
                draw.push(commands[index].clone());
                index += 1;
            }
            other => {
                let _ = other;
                draw.push(commands[index].clone());
                index += 1;
            }
        }
    }
    flush_draw(&mut items, &mut draw, &stack);
    Ok((items, index))
}

fn seed_clips(clips: &[Clip]) -> Vec<DrawCommand> {
    clips.iter().copied().map(DrawCommand::PushClip).collect()
}

fn flush_draw(items: &mut Vec<Item>, draw: &mut Vec<DrawCommand>, clips: &[Clip]) {
    for _ in clips {
        draw.push(DrawCommand::PopClip);
    }
    if draw.iter().any(is_draw) {
        items.push(Item::Draw {
            commands: std::mem::take(draw),
        });
    } else {
        draw.clear();
    }
}

fn is_draw(command: &DrawCommand) -> bool {
    !matches!(
        command,
        DrawCommand::PushClip(_)
            | DrawCommand::PopClip
            | DrawCommand::PushLayer(_)
            | DrawCommand::PopLayer
    )
}

fn physical_rect(rect: Rect, scale: f32) -> Rect {
    Rect::new(
        (rect.x * scale).round(),
        (rect.y * scale).round(),
        (rect.width * scale).round().max(0.0),
        (rect.height * scale).round().max(0.0),
    )
}

fn physical_corners(corners: vide_scene::Corners, scale: f32) -> [f32; 4] {
    [
        (corners.top_left * scale).max(0.0),
        (corners.top_right * scale).max(0.0),
        (corners.bottom_right * scale).max(0.0),
        (corners.bottom_left * scale).max(0.0),
    ]
}

fn state_for(layout: vk::ImageLayout) -> State {
    match layout {
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => ATTACHMENT,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => SAMPLED,
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL => TRANSFER_SRC,
        vk::ImageLayout::TRANSFER_DST_OPTIMAL => TRANSFER_DST,
        _ => UNDEFINED,
    }
}

fn transition_surface(gpu: &Gpu, cmd: vk::CommandBuffer, surface: &mut Surface, to: State) {
    if surface.layout == to.layout {
        return;
    }
    let from = if surface.layout == vk::ImageLayout::UNDEFINED {
        UNDEFINED
    } else {
        state_for(surface.layout)
    };
    render::transition(gpu, cmd, surface.image.handle, from, to);
    surface.layout = to.layout;
}

fn copy_image(
    gpu: &Gpu,
    cmd: vk::CommandBuffer,
    src: vk::Image,
    dst: vk::Image,
    size: PhysicalSize,
) {
    let region = vk::ImageCopy::default()
        .src_subresource(vk::ImageSubresourceLayers {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        })
        .dst_subresource(vk::ImageSubresourceLayers {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        })
        .extent(vk::Extent3D {
            width: size.width,
            height: size.height,
            depth: 1,
        });
    // SAFETY: `cmd` is recording, both images match `size`, and each is in
    // the transfer layout required for a copy.
    unsafe {
        gpu.raw.cmd_copy_image(
            cmd,
            src,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            dst,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[region],
        );
    }
}

fn set_viewport(gpu: &Gpu, cmd: vk::CommandBuffer, size: PhysicalSize) {
    let viewport = vk::Viewport {
        x: 0.0,
        y: 0.0,
        width: size.width as f32,
        height: size.height as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    };
    let scissor = vk::Rect2D {
        offset: vk::Offset2D::default(),
        extent: vk::Extent2D {
            width: size.width,
            height: size.height,
        },
    };
    // SAFETY: `cmd` is inside a render pass whose pipelines use dynamic
    // viewport and scissor state.
    unsafe {
        gpu.raw.cmd_set_viewport(cmd, 0, &[viewport]);
        gpu.raw.cmd_set_scissor(cmd, 0, &[scissor]);
    }
}

fn push_bytes(push: &CompositePush) -> [u8; COMPOSITE_PUSH as usize] {
    let mut bytes = [0u8; COMPOSITE_PUSH as usize];
    let mut offset = 0;
    let mut put = |chunk: &[u8]| {
        bytes[offset..offset + chunk.len()].copy_from_slice(chunk);
        offset += chunk.len();
    };
    for value in push
        .rect
        .into_iter()
        .chain(push.radii)
        .chain(push.viewport)
        .chain([push.opacity])
    {
        put(&value.to_ne_bytes());
    }
    put(&push.srgb_target.to_ne_bytes());
    put(&push.clip_count.to_ne_bytes());
    put(&[0; 12]);
    for rect in push.clip_rect.into_iter().chain(push.clip_radii) {
        for value in rect {
            put(&value.to_ne_bytes());
        }
    }
    bytes
}

fn pipeline_layout(
    gpu: &Gpu,
    set_layout: vk::DescriptorSetLayout,
    push: u32,
    stages: vk::ShaderStageFlags,
) -> Result<vk::PipelineLayout, VulkanError> {
    let layouts = [set_layout];
    let ranges = [vk::PushConstantRange::default()
        .stage_flags(stages)
        .size(push)];
    let info = vk::PipelineLayoutCreateInfo::default()
        .set_layouts(&layouts)
        .push_constant_ranges(&ranges);
    // SAFETY: The set layout is alive and the push range is within limits.
    unsafe { gpu.raw.create_pipeline_layout(&info, None) }.ctx("vkCreatePipelineLayout")
}

fn shader_module(gpu: &Gpu, spirv: &[u8]) -> Result<vk::ShaderModule, VulkanError> {
    let words: Vec<u32> = spirv
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let info = vk::ShaderModuleCreateInfo::default().code(&words);
    // SAFETY: The SPIR-V was compiled from the bundled shaders.
    unsafe { gpu.raw.create_shader_module(&info, None) }.ctx("vkCreateShaderModule")
}

fn graphics_pipeline(
    gpu: &Gpu,
    layout: vk::PipelineLayout,
    vertex_spv: &[u8],
    fragment_spv: &[u8],
    format: vk::Format,
    blend: bool,
    strip: bool,
) -> Result<vk::Pipeline, VulkanError> {
    let vertex = shader_module(gpu, vertex_spv)?;
    let fragment = match shader_module(gpu, fragment_spv) {
        Ok(module) => module,
        Err(e) => {
            // SAFETY: The module was never used.
            unsafe { gpu.raw.destroy_shader_module(vertex, None) };
            return Err(e);
        }
    };
    let stage = |stage, module| {
        vk::PipelineShaderStageCreateInfo::default()
            .stage(stage)
            .module(module)
            .name(c"main")
    };
    let stages = [
        stage(vk::ShaderStageFlags::VERTEX, vertex),
        stage(vk::ShaderStageFlags::FRAGMENT, fragment),
    ];
    let input = vk::PipelineVertexInputStateCreateInfo::default();
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(if strip {
        vk::PrimitiveTopology::TRIANGLE_STRIP
    } else {
        vk::PrimitiveTopology::TRIANGLE_LIST
    });
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let attachments = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(blend)
        .src_color_blend_factor(vk::BlendFactor::ONE)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend_state = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
    let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
    let formats = [format];
    let mut rendering =
        vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&input)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blend_state)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut rendering);
    // SAFETY: Every referenced object is alive and the state structs outlive
    // the call. Modules may be destroyed once the pipeline exists.
    let result = unsafe {
        let result = gpu
            .raw
            .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None);
        gpu.raw.destroy_shader_module(vertex, None);
        gpu.raw.destroy_shader_module(fragment, None);
        result
    };
    result
        .map_err(|(_, e)| e)
        .ctx("vkCreateGraphicsPipelines")
        .map(|pipelines| pipelines[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use vide_scene::Layer;

    #[test]
    fn groups_commands_into_layers() {
        let mut commands = vec![DrawCommand::Quad(vide_scene::Quad::new(
            Rect::new(0.0, 0.0, 10.0, 10.0),
            Color::WHITE,
        ))];
        commands.push(DrawCommand::PushLayer(Layer::new(Rect::new(
            0.0, 0.0, 10.0, 10.0,
        ))));
        commands.push(DrawCommand::Quad(vide_scene::Quad::new(
            Rect::new(2.0, 2.0, 4.0, 4.0),
            Color::BLACK,
        )));
        commands.push(DrawCommand::PopLayer);
        let (items, index) = parse(&commands, 0, &[]).unwrap();
        assert_eq!(index, commands.len());
        assert_eq!(items.len(), 2);
        assert!(matches!(items[0], Item::Draw { .. }));
        assert!(matches!(items[1], Item::Layer { .. }));
    }
}
