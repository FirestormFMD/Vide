//! The instanced quad pipeline, its descriptors and the texture table.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ash::vk;
use vide_scene::{DisplayList, PhysicalSize, Texture, TextureFormat, TextureUpdate, WeakTexture};

use crate::batch::FrameData;
use crate::cache::PipelineCache;
use crate::device::Gpu;
use crate::render::{self, State};
use crate::resources::{Buffer, Image};
use crate::{VkContext, VulkanError};

const VERTEX_SPIRV: &[u8] = include_bytes!("../shaders/quad.vert.spv");
const FRAGMENT_SPIRV: &[u8] = include_bytes!("../shaders/quad.frag.spv");

/// Upper bound on simultaneously resident textures.
const MAX_TEXTURES: u32 = 1024;
const PUSH_SIZE: u32 = 12;

const SAMPLED: State = State {
    layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
};
const UPLOADING: State = State {
    layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
    stage: vk::PipelineStageFlags2::COPY,
    access: vk::AccessFlags2::TRANSFER_WRITE,
};

/// Shared 2D rendering state for one device.
pub(crate) struct Shared {
    state: RefCell<Quads>,
    scene: RefCell<crate::scene3d::Scene3d>,
    pub gpu: Rc<Gpu>,
}

struct Resident {
    image: Image,
    slot: u32,
    /// Version held by the GPU image, or `None` before the first upload.
    version: Option<u64>,
    source: WeakTexture,
    last_used: u64,
}

struct Quads {
    cache: Option<PipelineCache>,
    sampler: vk::Sampler,
    texture_layout: vk::DescriptorSetLayout,
    frame_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pool: vk::DescriptorPool,
    texture_set: vk::DescriptorSet,
    pipelines: Vec<(vk::Format, vk::Pipeline)>,
    capacity: u32,
    textures: HashMap<u64, Resident>,
    /// Free slots and the timeline value after which each may be reused.
    free: Vec<(u32, u64)>,
    frame: u64,
    uploads: Vec<(u64, TextureUpdate)>,
}

fn descriptor_pool(
    gpu: &Gpu,
    flags: vk::DescriptorPoolCreateFlags,
    ty: vk::DescriptorType,
    count: u32,
) -> Result<vk::DescriptorPool, VulkanError> {
    let sizes = [vk::DescriptorPoolSize {
        ty,
        descriptor_count: count,
    }];
    let info = vk::DescriptorPoolCreateInfo::default()
        .flags(flags)
        .max_sets(1)
        .pool_sizes(&sizes);
    // SAFETY: The device is alive and the info is valid.
    unsafe { gpu.raw.create_descriptor_pool(&info, None) }.ctx("vkCreateDescriptorPool")
}

fn allocate_set(
    gpu: &Gpu,
    pool: vk::DescriptorPool,
    layout: vk::DescriptorSetLayout,
) -> Result<vk::DescriptorSet, VulkanError> {
    let layouts = [layout];
    let info = vk::DescriptorSetAllocateInfo::default()
        .descriptor_pool(pool)
        .set_layouts(&layouts);
    // SAFETY: Pool and layout are alive and the pool was sized for one set.
    let sets =
        unsafe { gpu.raw.allocate_descriptor_sets(&info) }.ctx("vkAllocateDescriptorSets")?;
    Ok(sets[0])
}

impl Shared {
    pub fn new(gpu: Rc<Gpu>, cache_dir: Option<&std::path::Path>) -> Result<Self, VulkanError> {
        let capacity = gpu.texture_slots.min(MAX_TEXTURES);
        let scene = crate::scene3d::Scene3d::new(gpu.clone())?;
        let shared = Self {
            scene: RefCell::new(scene),
            state: RefCell::new(Quads {
                cache: Some(PipelineCache::new(&gpu, cache_dir)?),
                sampler: vk::Sampler::null(),
                texture_layout: vk::DescriptorSetLayout::null(),
                frame_layout: vk::DescriptorSetLayout::null(),
                layout: vk::PipelineLayout::null(),
                pool: vk::DescriptorPool::null(),
                texture_set: vk::DescriptorSet::null(),
                pipelines: Vec::new(),
                capacity,
                textures: HashMap::new(),
                free: (0..capacity).rev().map(|slot| (slot, 0)).collect(),
                frame: 0,
                uploads: Vec::new(),
            }),
            gpu,
        };
        // On error `Drop` releases whatever was created.
        shared.state.borrow_mut().init(&shared.gpu)?;
        Ok(shared)
    }

    pub fn capacity(&self) -> u32 {
        self.state.borrow().capacity
    }

    /// Renders 3D viewport commands into their destination textures.
    pub fn refresh_viewports(&self, list: &DisplayList) -> Result<(), VulkanError> {
        self.scene.borrow_mut().refresh(list)
    }

    pub fn resident(&self) -> usize {
        self.state.borrow().textures.len()
    }

    /// Creates the pipeline for `format` ahead of the first frame.
    pub fn pipeline(&self, format: vk::Format) -> Result<vk::Pipeline, VulkanError> {
        self.state.borrow_mut().pipeline(&self.gpu, format)
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = self.gpu.wait_idle();
        let q = self.state.get_mut();
        q.textures.clear();
        let d = &self.gpu.raw;
        // SAFETY: The device is idle, every per-frame object was dropped
        // before the last `Rc<Shared>`, and null handles are ignored.
        unsafe {
            for (_, pipeline) in q.pipelines.drain(..) {
                d.destroy_pipeline(pipeline, None);
            }
            if let Some(mut cache) = q.cache.take() {
                cache.save(&self.gpu);
                d.destroy_pipeline_cache(cache.handle, None);
            }
            d.destroy_descriptor_pool(q.pool, None);
            d.destroy_pipeline_layout(q.layout, None);
            d.destroy_descriptor_set_layout(q.texture_layout, None);
            d.destroy_descriptor_set_layout(q.frame_layout, None);
            d.destroy_sampler(q.sampler, None);
        }
    }
}

impl Quads {
    fn init(&mut self, gpu: &Gpu) -> Result<(), VulkanError> {
        let sampler = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR)
            .min_filter(vk::Filter::LINEAR)
            .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .max_lod(0.0);
        // SAFETY: The device is alive and the info is valid.
        self.sampler = unsafe { gpu.raw.create_sampler(&sampler, None) }.ctx("vkCreateSampler")?;

        let samplers = vec![self.sampler; self.capacity as usize];
        let texture_binding = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(self.capacity)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            .immutable_samplers(&samplers)];
        let flags = [vk::DescriptorBindingFlags::PARTIALLY_BOUND
            | vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
            | vk::DescriptorBindingFlags::UPDATE_UNUSED_WHILE_PENDING];
        let mut flag_info =
            vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&flags);
        let texture_info = vk::DescriptorSetLayoutCreateInfo::default()
            .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
            .bindings(&texture_binding)
            .push_next(&mut flag_info);

        let frame_bindings = [0, 1, 2].map(|binding| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(binding)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(1)
                .stage_flags(if binding == 0 {
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT
                } else {
                    vk::ShaderStageFlags::FRAGMENT
                })
        });
        let frame_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&frame_bindings);

        // SAFETY: The create infos are valid, the required descriptor
        // indexing features are enabled, and `capacity` is within limits.
        unsafe {
            self.texture_layout = gpu
                .raw
                .create_descriptor_set_layout(&texture_info, None)
                .ctx("vkCreateDescriptorSetLayout")?;
            self.frame_layout = gpu
                .raw
                .create_descriptor_set_layout(&frame_info, None)
                .ctx("vkCreateDescriptorSetLayout")?;
            let layouts = [self.texture_layout, self.frame_layout];
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
                .size(PUSH_SIZE)];
            let info = vk::PipelineLayoutCreateInfo::default()
                .set_layouts(&layouts)
                .push_constant_ranges(&ranges);
            self.layout = gpu
                .raw
                .create_pipeline_layout(&info, None)
                .ctx("vkCreatePipelineLayout")?;
        }
        self.pool = descriptor_pool(
            gpu,
            vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND,
            vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            self.capacity,
        )?;
        self.texture_set = allocate_set(gpu, self.pool, self.texture_layout)?;
        Ok(())
    }

    fn pipeline(&mut self, gpu: &Gpu, format: vk::Format) -> Result<vk::Pipeline, VulkanError> {
        if let Some((_, p)) = self.pipelines.iter().find(|(f, _)| *f == format) {
            return Ok(*p);
        }
        let vertex = shader_module(gpu, VERTEX_SPIRV)?;
        let fragment = match shader_module(gpu, FRAGMENT_SPIRV) {
            Ok(m) => m,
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
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_STRIP);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        // Premultiplied source-over blending.
        let attachments = [vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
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
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(self.layout)
            .push_next(&mut rendering);
        let cache = self
            .cache
            .as_ref()
            .map_or(vk::PipelineCache::null(), |c| c.handle);
        // SAFETY: Every referenced object is alive and the state structs
        // outlive the call. Modules may be destroyed once the pipeline exists.
        let result = unsafe {
            let result = gpu.raw.create_graphics_pipelines(cache, &[info], None);
            gpu.raw.destroy_shader_module(vertex, None);
            gpu.raw.destroy_shader_module(fragment, None);
            result
        };
        let pipeline = result
            .map_err(|(_, e)| e)
            .ctx("vkCreateGraphicsPipelines")?[0];
        self.pipelines.push((format, pipeline));
        if let Some(cache) = &mut self.cache {
            cache.save(gpu);
        }
        Ok(pipeline)
    }

    fn evict(&mut self, gpu: &Gpu, id: u64) {
        if let Some(resident) = self.textures.remove(&id) {
            self.free.push((resident.slot, gpu.submitted()));
        }
    }

    fn take_slot(&mut self, gpu: &Gpu) -> Result<u32, VulkanError> {
        if self.free.is_empty() {
            // Make room by dropping the least recently used texture that
            // this frame does not need.
            let victim = self
                .textures
                .iter()
                .filter(|(_, r)| r.last_used != self.frame)
                .min_by_key(|(_, r)| r.last_used)
                .map(|(id, _)| *id)
                .ok_or(VulkanError::TooManyTextures(self.capacity))?;
            self.evict(gpu, victim);
        }
        // Prefer the slot that has been free the longest.
        let index = (0..self.free.len())
            .min_by_key(|&i| self.free[i].1)
            .unwrap_or(0);
        let (slot, after) = self.free.swap_remove(index);
        // A slot may only be rewritten once no pending frame reads it.
        gpu.wait(after)?;
        Ok(slot)
    }

    fn slot(&mut self, gpu: &Rc<Gpu>, texture: &Texture) -> Result<u32, VulkanError> {
        let id = texture.id();
        if !self.textures.contains_key(&id) {
            let format = match texture.format() {
                TextureFormat::Rgba8 => vk::Format::R8G8B8A8_UNORM,
                TextureFormat::Alpha8 | TextureFormat::R8 => vk::Format::R8_UNORM,
                TextureFormat::Rg8 => vk::Format::R8G8_UNORM,
            };
            let image = Image::new(
                gpu,
                texture.size(),
                format,
                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            )?;
            let slot = self.take_slot(gpu)?;
            let info = [vk::DescriptorImageInfo::default()
                .image_view(image.view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let write = vk::WriteDescriptorSet::default()
                .dst_set(self.texture_set)
                .dst_binding(0)
                .dst_array_element(slot)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&info);
            // SAFETY: `slot` is in range and unused by pending work, and the
            // binding allows updates while other slots are in use.
            unsafe { gpu.raw.update_descriptor_sets(&[write], &[]) };
            self.textures.insert(
                id,
                Resident {
                    image,
                    slot,
                    version: None,
                    source: texture.downgrade(),
                    last_used: 0,
                },
            );
        }
        let resident = self.textures.get_mut(&id).expect("inserted above");
        if resident.last_used != self.frame {
            resident.last_used = self.frame;
            if let Some(update) = texture.changes_since(resident.version) {
                self.uploads.push((id, update));
            }
        }
        Ok(resident.slot)
    }
}

fn shader_module(gpu: &Gpu, spirv: &[u8]) -> Result<vk::ShaderModule, VulkanError> {
    let words: Vec<u32> = spirv
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let info = vk::ShaderModuleCreateInfo::default().code(&words);
    // SAFETY: The SPIR-V was compiled from the bundled shaders at build time.
    unsafe { gpu.raw.create_shader_module(&info, None) }.ctx("vkCreateShaderModule")
}

/// Grows `buffer` to hold at least `len` bytes. Returns whether it changed.
fn reserve(
    gpu: &Rc<Gpu>,
    buffer: &mut Option<Buffer>,
    len: usize,
    usage: vk::BufferUsageFlags,
) -> Result<bool, VulkanError> {
    if buffer.as_ref().is_some_and(|b| b.len >= len) {
        return Ok(false);
    }
    let size = len.max(16 * 1024).next_power_of_two();
    *buffer = Some(Buffer::upload(gpu, size, usage)?);
    Ok(true)
}

/// Buffers and descriptors owned by one frame in flight.
pub(crate) struct FrameResources {
    data: FrameData,
    storage: Option<Buffer>,
    staging: Option<Buffer>,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    bound: [usize; 5],
    pipeline: vk::Pipeline,
    shared: Rc<Shared>,
}

impl FrameResources {
    pub fn new(shared: &Rc<Shared>) -> Result<Self, VulkanError> {
        let gpu = &shared.gpu;
        let pool = descriptor_pool(
            gpu,
            vk::DescriptorPoolCreateFlags::empty(),
            vk::DescriptorType::STORAGE_BUFFER,
            3,
        )?;
        let mut frame = Self {
            data: FrameData::default(),
            storage: None,
            staging: None,
            pool,
            set: vk::DescriptorSet::null(),
            bound: [0; 5],
            pipeline: vk::Pipeline::null(),
            shared: shared.clone(),
        };
        frame.set = allocate_set(gpu, pool, shared.state.borrow().frame_layout)?;
        Ok(frame)
    }

    /// Renders 3D viewports into their destination textures.
    pub fn refresh_viewports(&self, list: &DisplayList) -> Result<(), VulkanError> {
        self.shared.refresh_viewports(list)
    }

    /// Starts a frame, drops dead textures and records texture uploads for `list`.
    pub fn begin_frame(&mut self, list: &DisplayList) -> Result<(), VulkanError> {
        let gpu = &self.shared.gpu;
        let mut guard = self.shared.state.borrow_mut();
        let q = &mut *guard;

        q.frame += 1;
        q.uploads.clear();
        let dead: Vec<u64> = q
            .textures
            .iter()
            .filter(|(_, r)| !r.source.is_alive())
            .map(|(id, _)| *id)
            .collect();
        for id in dead {
            q.evict(gpu, id);
        }
        for command in list.commands() {
            match command {
                vide_scene::DrawCommand::Image(image) => {
                    q.slot(gpu, &image.texture)?;
                }
                vide_scene::DrawCommand::Video(video) => {
                    q.slot(gpu, &video.luma)?;
                    if video.chroma.format() != vide_scene::TextureFormat::Rgba8 {
                        q.slot(gpu, &video.chroma)?;
                    }
                }
                vide_scene::DrawCommand::Glyphs(run) => {
                    q.slot(gpu, &run.atlas)?;
                }
                vide_scene::DrawCommand::Viewport(view) => {
                    q.slot(gpu, &view.texture)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Builds instances for one flat command slice. Call [`begin_frame`] first.
    pub fn prepare_commands(
        &mut self,
        commands: &[vide_scene::DrawCommand],
        scale: f32,
        size: PhysicalSize,
        format: vk::Format,
    ) -> Result<(), VulkanError> {
        let shared = self.shared.clone();
        let gpu = shared.gpu.clone();
        {
            let mut guard = shared.state.borrow_mut();
            let q = &mut *guard;
            self.data
                .build_commands(commands, scale, size, |t| q.slot(&gpu, t))?;
        }
        let mut guard = shared.state.borrow_mut();
        self.finish_prepare(&mut guard, &gpu, format)
    }

    fn finish_prepare(
        &mut self,
        q: &mut Quads,
        gpu: &Rc<Gpu>,
        format: vk::Format,
    ) -> Result<(), VulkanError> {
        if self.data.instance_count() == 0 {
            return Ok(());
        }
        self.pipeline = q.pipeline(gpu, format)?;

        // All three arrays share one buffer. Empty arrays still get a
        // valid range so every binding is populated.
        let align = (gpu.properties.limits.min_storage_buffer_offset_alignment as usize).max(16);
        let parts = [&self.data.instances, &self.data.stops, &self.data.clips];
        let mut offsets = [0usize; 3];
        let mut ranges = [0usize; 3];
        let mut end = 0usize;
        for i in 0..3 {
            offsets[i] = end;
            ranges[i] = parts[i].len().max(64);
            end = (end + ranges[i]).next_multiple_of(align);
        }
        if ranges
            .iter()
            .any(|&r| r > gpu.properties.limits.max_storage_buffer_range as usize)
        {
            return Err(VulkanError::Allocation(
                "the frame has too many draw commands".into(),
            ));
        }
        if reserve(
            gpu,
            &mut self.storage,
            end,
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )? {
            self.bound = [0; 5];
        }
        let storage = self.storage.as_mut().expect("reserved above");
        for i in 0..3 {
            storage.write(offsets[i], parts[i])?;
        }
        let bound = [ranges[0], offsets[1], ranges[1], offsets[2], ranges[2]];
        if bound != self.bound {
            let infos: [_; 3] = std::array::from_fn(|i| {
                [vk::DescriptorBufferInfo::default()
                    .buffer(storage.handle)
                    .offset(offsets[i] as u64)
                    .range(ranges[i] as u64)]
            });
            let writes: [_; 3] = std::array::from_fn(|i| {
                vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(i as u32)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&infos[i])
            });
            // SAFETY: This frame slot is idle and every range lies inside
            // the buffer at a valid alignment.
            unsafe { gpu.raw.update_descriptor_sets(&writes, &[]) };
            self.bound = bound;
        }
        Ok(())
    }

    /// Records pending texture copies. Must run outside a render pass.
    pub fn record_uploads(&self, cmd: vk::CommandBuffer) {
        let gpu = &self.shared.gpu;
        let mut guard = self.shared.state.borrow_mut();
        let q = &mut *guard;
        let Some(staging) = &self.staging else { return };
        let mut offset = 0u64;
        for (id, update) in q.uploads.drain(..) {
            let Some(resident) = q.textures.get_mut(&id) else {
                continue;
            };
            let before = if resident.version.is_some() {
                SAMPLED
            } else {
                State {
                    layout: vk::ImageLayout::UNDEFINED,
                    stage: vk::PipelineStageFlags2::NONE,
                    access: vk::AccessFlags2::NONE,
                }
            };
            let image = resident.image.handle;
            render::transition(gpu, cmd, image, before, UPLOADING);
            let r = update.region;
            let region = vk::BufferImageCopy::default()
                .buffer_offset(offset)
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_offset(vk::Offset3D {
                    x: r.x as i32,
                    y: r.y as i32,
                    z: 0,
                })
                .image_extent(vk::Extent3D {
                    width: r.width,
                    height: r.height,
                    depth: 1,
                });
            // SAFETY: `cmd` is recording, the image is in the transfer
            // layout, the region is inside it, and the staging buffer holds
            // the region's pixels at `offset`.
            unsafe {
                gpu.raw.cmd_copy_buffer_to_image(
                    cmd,
                    staging.handle,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[region],
                );
            }
            render::transition(gpu, cmd, image, UPLOADING, SAMPLED);
            resident.version = Some(update.version);
            offset += update.pixels.len().next_multiple_of(4) as u64;
        }
    }

    /// Writes queued texture uploads into the staging buffer.
    pub fn stage_uploads(&mut self) -> Result<(), VulkanError> {
        let gpu = &self.shared.gpu;
        let guard = self.shared.state.borrow();
        let staging_len: usize = guard
            .uploads
            .iter()
            .map(|(_, u)| u.pixels.len().next_multiple_of(4))
            .sum();
        drop(guard);
        if staging_len == 0 {
            return Ok(());
        }
        reserve(
            gpu,
            &mut self.staging,
            staging_len,
            vk::BufferUsageFlags::TRANSFER_SRC,
        )?;
        let guard = self.shared.state.borrow();
        let staging = self.staging.as_mut().expect("reserved above");
        let mut offset = 0;
        for (_, update) in &guard.uploads {
            staging.write(offset, &update.pixels)?;
            offset += update.pixels.len().next_multiple_of(4);
        }
        Ok(())
    }

    /// Forgets GPU texture contents after a recorded frame was not submitted.
    pub fn abandon(&self) {
        let mut q = self.shared.state.borrow_mut();
        let ids: Vec<u64> = q.textures.keys().copied().collect();
        for id in ids {
            q.evict(&self.shared.gpu, id);
        }
    }

    /// Records the draw calls inside an active render pass.
    pub fn draw(&self, cmd: vk::CommandBuffer, size: PhysicalSize, srgb: bool) {
        if self.data.batches.is_empty() {
            return;
        }
        let d = &self.shared.gpu.raw;
        let q = self.shared.state.borrow();
        let viewport = vk::Viewport {
            x: 0.0,
            y: 0.0,
            width: size.width as f32,
            height: size.height as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        };
        let mut push = [0u8; PUSH_SIZE as usize];
        push[0..4].copy_from_slice(&viewport.width.to_ne_bytes());
        push[4..8].copy_from_slice(&viewport.height.to_ne_bytes());
        push[8..12].copy_from_slice(&u32::from(srgb).to_ne_bytes());
        // SAFETY: `cmd` is inside a render pass whose format matches the
        // pipeline, both descriptor sets are populated, scissors lie within
        // the target, and instance ranges lie within the storage buffer.
        unsafe {
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                q.layout,
                0,
                &[q.texture_set, self.set],
                &[],
            );
            d.cmd_push_constants(
                cmd,
                q.layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                &push,
            );
            d.cmd_set_viewport(cmd, 0, &[viewport]);
            for batch in &self.data.batches {
                let [l, t, r, b] = batch.scissor;
                let scissor = vk::Rect2D {
                    offset: vk::Offset2D {
                        x: l as i32,
                        y: t as i32,
                    },
                    extent: vk::Extent2D {
                        width: r - l,
                        height: b - t,
                    },
                };
                d.cmd_set_scissor(cmd, 0, &[scissor]);
                d.cmd_draw(cmd, 4, batch.count, 0, batch.first);
            }
        }
    }
}

impl Drop for FrameResources {
    fn drop(&mut self) {
        // SAFETY: Owners wait for this slot's submission before dropping it.
        unsafe { self.shared.gpu.raw.destroy_descriptor_pool(self.pool, None) };
    }
}
