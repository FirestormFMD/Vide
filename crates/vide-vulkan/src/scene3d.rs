//! Offscreen 3D viewport rendering into CPU textures.

use std::collections::HashMap;
use std::rc::Rc;

use ash::vk;
use glam::{Mat4, Vec3, Vec4};
use vide_scene::{
    Camera, DisplayList, DrawCommand, PhysicalSize, Projection, SceneModel, ShadeMode, Texture,
    ViewportDraw,
};

use crate::device::Gpu;
use crate::render::{self, State};
use crate::resources::{Buffer, Image};
use crate::{VkContext, VulkanError};

const MESH_VERT: &[u8] = include_bytes!("../shaders/mesh.vert.spv");
const MESH_FRAG: &[u8] = include_bytes!("../shaders/mesh.frag.spv");
const LINE_VERT: &[u8] = include_bytes!("../shaders/line.vert.spv");
const LINE_FRAG: &[u8] = include_bytes!("../shaders/line.frag.spv");

const COLOR_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

#[repr(C)]
#[derive(Clone, Copy)]
struct SceneUniform {
    mvp: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    key_dir: [f32; 4],
    fill_dir: [f32; 4],
    albedo: [f32; 4],
    params: [f32; 4],
}

struct GpuMesh {
    vertices: Buffer,
    indices: Buffer,
    edges: Buffer,
    index_count: u32,
    edge_count: u32,
    _map: Option<Texture>,
}

struct Target {
    color: Image,
    depth: Image,
    readback: Buffer,
    size: PhysicalSize,
}

/// Shared 3D pipelines and mesh cache.
pub(crate) struct Scene3d {
    gpu: Rc<Gpu>,
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    sampler: vk::Sampler,
    mesh_pipeline: vk::Pipeline,
    line_pipeline: vk::Pipeline,
    commands: vk::CommandBuffer,
    submitted: u64,
    meshes: HashMap<u64, GpuMesh>,
    targets: HashMap<u64, Target>,
    last: HashMap<u64, ViewportDraw>,
    white: Texture,
}

impl Scene3d {
    pub fn new(gpu: Rc<Gpu>) -> Result<Self, VulkanError> {
        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        ];
        let layout_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        // SAFETY: The device is alive and the bindings are complete.
        let set_layout = unsafe { gpu.raw.create_descriptor_set_layout(&layout_info, None) }
            .ctx("vkCreateDescriptorSetLayout")?;
        let set_layouts = [set_layout];
        let pipeline_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts);
        // SAFETY: `set_layout` was just created on this device.
        let layout = unsafe { gpu.raw.create_pipeline_layout(&pipeline_info, None) }
            .ctx("vkCreatePipelineLayout")?;
        let pool_sizes = [
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::UNIFORM_BUFFER,
                descriptor_count: 1,
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                descriptor_count: 1,
            },
        ];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&pool_sizes);
        // SAFETY: The device is alive.
        let pool = unsafe { gpu.raw.create_descriptor_pool(&pool_info, None) }
            .ctx("vkCreateDescriptorPool")?;
        let sampler_info = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR)
            .min_filter(vk::Filter::LINEAR)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE);
        // SAFETY: The device is alive.
        let sampler =
            unsafe { gpu.raw.create_sampler(&sampler_info, None) }.ctx("vkCreateSampler")?;
        let mesh_pipeline = create_pipeline(
            &gpu,
            layout,
            MESH_VERT,
            MESH_FRAG,
            true,
            vk::PrimitiveTopology::TRIANGLE_LIST,
        )?;
        let line_pipeline = create_pipeline(
            &gpu,
            layout,
            LINE_VERT,
            LINE_FRAG,
            false,
            vk::PrimitiveTopology::LINE_LIST,
        )?;
        let commands = gpu.allocate_commands(1)?[0];
        let white = Texture::from_rgba8(PhysicalSize::new(1, 1), &[255, 255, 255, 255])
            .expect("1x1 texture");
        Ok(Self {
            gpu,
            layout,
            set_layout,
            pool,
            sampler,
            mesh_pipeline,
            line_pipeline,
            commands,
            submitted: 0,
            meshes: HashMap::new(),
            targets: HashMap::new(),
            last: HashMap::new(),
            white,
        })
    }

    /// Renders every viewport command into its destination texture.
    pub fn refresh(&mut self, list: &DisplayList) -> Result<(), VulkanError> {
        let views: Vec<ViewportDraw> = list
            .commands()
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Viewport(v) => Some(v.clone()),
                _ => None,
            })
            .collect();
        if views.is_empty() {
            return Ok(());
        }
        for view in views {
            if self.last.get(&view.texture.id()) == Some(&view)
                && self
                    .targets
                    .get(&view.texture.id())
                    .is_some_and(|t| t.size == view.texture.size())
            {
                continue;
            }
            self.draw_view(&view)?;
            self.last.insert(view.texture.id(), view);
        }
        Ok(())
    }

    fn draw_view(&mut self, view: &ViewportDraw) -> Result<(), VulkanError> {
        let size = view.texture.size();
        if size.is_empty() {
            return Ok(());
        }
        self.ensure_mesh(&view.model)?;
        self.ensure_target(view.texture.id(), size)?;
        let gpu = self.gpu.clone();
        gpu.wait(self.submitted)?;

        let uniform = scene_uniform(view, size);
        let mut ubo = Buffer::upload(
            &gpu,
            std::mem::size_of::<SceneUniform>(),
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        ubo.write(0, bytes_of(&uniform))?;

        let map = view.model.map.clone().unwrap_or_else(|| self.white.clone());
        let map_image = self.upload_map(&map)?;

        let set = {
            let layouts = [self.set_layout];
            let info = vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(self.pool)
                .set_layouts(&layouts);
            // SAFETY: The pool is reset after the previous viewport finished.
            unsafe { gpu.raw.allocate_descriptor_sets(&info) }.ctx("vkAllocateDescriptorSets")?[0]
        };
        let buffer_info = [vk::DescriptorBufferInfo::default()
            .buffer(ubo.handle)
            .range(std::mem::size_of::<SceneUniform>() as u64)];
        let image_info = [vk::DescriptorImageInfo::default()
            .sampler(self.sampler)
            .image_view(map_image.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let writes = [
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .buffer_info(&buffer_info),
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&image_info),
        ];
        // SAFETY: The set was just allocated and the resources are alive.
        unsafe { gpu.raw.update_descriptor_sets(&writes, &[]) };

        let cmd = self.commands;
        render::begin(&gpu, cmd)?;
        let target = self.targets.get(&view.texture.id()).expect("target");
        let color_undef = State {
            layout: vk::ImageLayout::UNDEFINED,
            stage: vk::PipelineStageFlags2::TOP_OF_PIPE,
            access: vk::AccessFlags2::NONE,
        };
        let color_attach = State {
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        };
        let depth_attach = State {
            layout: vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
        };
        render::transition(&gpu, cmd, target.color.handle, color_undef, color_attach);
        transition_depth(&gpu, cmd, target.depth.handle, color_undef, depth_attach);

        let mut clear = view.background.to_premultiplied_f32();
        let color_attachment = [vk::RenderingAttachmentInfo::default()
            .image_view(target.color.view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: clear },
            })];
        let _ = &mut clear;
        let depth_attachment = vk::RenderingAttachmentInfo::default()
            .image_view(target.depth.view)
            .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::DONT_CARE)
            .clear_value(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            });
        let rendering = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: vk::Extent2D {
                    width: size.width,
                    height: size.height,
                },
            })
            .layer_count(1)
            .color_attachments(&color_attachment)
            .depth_attachment(&depth_attachment);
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
        let mesh = self.meshes.get(&view.model.id).expect("mesh");
        // SAFETY: Dynamic rendering is enabled and the attachments match `size`.
        unsafe {
            gpu.raw.cmd_begin_rendering(cmd, &rendering);
            gpu.raw.cmd_set_viewport(cmd, 0, &[viewport]);
            gpu.raw.cmd_set_scissor(cmd, 0, &[scissor]);
            gpu.raw.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.layout,
                0,
                &[set],
                &[],
            );
            if view.mode == ShadeMode::Wireframe {
                gpu.raw
                    .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.line_pipeline);
                gpu.raw
                    .cmd_bind_vertex_buffers(cmd, 0, &[mesh.vertices.handle], &[0]);
                gpu.raw
                    .cmd_bind_index_buffer(cmd, mesh.edges.handle, 0, vk::IndexType::UINT32);
                gpu.raw.cmd_draw_indexed(cmd, mesh.edge_count, 1, 0, 0, 0);
            } else {
                gpu.raw
                    .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.mesh_pipeline);
                gpu.raw
                    .cmd_bind_vertex_buffers(cmd, 0, &[mesh.vertices.handle], &[0]);
                gpu.raw
                    .cmd_bind_index_buffer(cmd, mesh.indices.handle, 0, vk::IndexType::UINT32);
                gpu.raw.cmd_draw_indexed(cmd, mesh.index_count, 1, 0, 0, 0);
            }
            gpu.raw.cmd_end_rendering(cmd);
        }

        let copy_src = State {
            layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            stage: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::TRANSFER_READ,
        };
        render::transition(&gpu, cmd, target.color.handle, color_attach, copy_src);
        let region = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width: size.width,
                height: size.height,
                depth: 1,
            });
        let to_host = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        let dependency = vk::DependencyInfo::default().memory_barriers(&to_host);
        // SAFETY: The color image is in TRANSFER_SRC and the buffer is large enough.
        unsafe {
            gpu.raw.cmd_copy_image_to_buffer(
                cmd,
                target.color.handle,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                target.readback.handle,
                &[region],
            );
            gpu.raw.cmd_pipeline_barrier2(cmd, &dependency);
        }
        self.submitted = render::end(&gpu, cmd).and_then(|()| gpu.submit(cmd, None, None))?;
        gpu.wait(self.submitted)?;
        let pixels = target.readback.read()?;
        let _ = view.texture.update(view.texture.bounds(), &pixels);
        // SAFETY: The submit that used the set has completed.
        unsafe {
            gpu.raw
                .reset_descriptor_pool(self.pool, vk::DescriptorPoolResetFlags::empty())
        }
        .ctx("vkResetDescriptorPool")?;
        drop(map_image);
        drop(ubo);
        Ok(())
    }

    fn ensure_mesh(&mut self, model: &SceneModel) -> Result<(), VulkanError> {
        if self.meshes.contains_key(&model.id) {
            return Ok(());
        }
        let mut vertex_bytes = Vec::with_capacity(model.vertices.len() * 32);
        for v in model.vertices.iter() {
            for c in v.position.iter().chain(v.normal.iter()).chain(v.uv.iter()) {
                vertex_bytes.extend_from_slice(&c.to_ne_bytes());
            }
        }
        let mut index_bytes = Vec::with_capacity(model.indices.len() * 4);
        for i in model.indices.iter() {
            index_bytes.extend_from_slice(&i.to_ne_bytes());
        }
        let mut edge_bytes = Vec::with_capacity(model.edges.len() * 4);
        for i in model.edges.iter() {
            edge_bytes.extend_from_slice(&i.to_ne_bytes());
        }
        let mut vertices = Buffer::upload(
            &self.gpu,
            vertex_bytes.len().max(4),
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        vertices.write(0, &vertex_bytes)?;
        let mut indices = Buffer::upload(
            &self.gpu,
            index_bytes.len().max(4),
            vk::BufferUsageFlags::INDEX_BUFFER,
        )?;
        indices.write(0, &index_bytes)?;
        let mut edges = Buffer::upload(
            &self.gpu,
            edge_bytes.len().max(4),
            vk::BufferUsageFlags::INDEX_BUFFER,
        )?;
        if !edge_bytes.is_empty() {
            edges.write(0, &edge_bytes)?;
        }
        self.meshes.insert(
            model.id,
            GpuMesh {
                vertices,
                indices,
                edges,
                index_count: model.indices.len() as u32,
                edge_count: model.edges.len() as u32,
                _map: model.map.clone(),
            },
        );
        Ok(())
    }

    fn ensure_target(&mut self, id: u64, size: PhysicalSize) -> Result<(), VulkanError> {
        if self.targets.get(&id).is_some_and(|t| t.size == size) {
            return Ok(());
        }
        let color = Image::new(
            &self.gpu,
            size,
            COLOR_FORMAT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        let depth = Image::new_aspect(
            &self.gpu,
            size,
            DEPTH_FORMAT,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            vk::ImageAspectFlags::DEPTH,
        )?;
        let readback = Buffer::readback(&self.gpu, size.area() as usize * 4)?;
        self.targets.insert(
            id,
            Target {
                color,
                depth,
                readback,
                size,
            },
        );
        Ok(())
    }

    fn upload_map(&mut self, texture: &Texture) -> Result<Image, VulkanError> {
        let image = Image::new(
            &self.gpu,
            texture.size(),
            vk::Format::R8G8B8A8_UNORM,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
        )?;
        let pixels = texture.with_pixels(|p| p.to_vec());
        let mut staging = Buffer::upload(
            &self.gpu,
            pixels.len().max(4),
            vk::BufferUsageFlags::TRANSFER_SRC,
        )?;
        staging.write(0, &pixels)?;
        let cmd = self.commands;
        self.gpu.wait(self.submitted)?;
        render::begin(&self.gpu, cmd)?;
        let undef = State {
            layout: vk::ImageLayout::UNDEFINED,
            stage: vk::PipelineStageFlags2::TOP_OF_PIPE,
            access: vk::AccessFlags2::NONE,
        };
        let dst = State {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        let sampled = State {
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        };
        render::transition(&self.gpu, cmd, image.handle, undef, dst);
        let region = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width: texture.size().width,
                height: texture.size().height,
                depth: 1,
            });
        // SAFETY: The image is in TRANSFER_DST and the staging buffer holds the pixels.
        unsafe {
            self.gpu.raw.cmd_copy_buffer_to_image(
                cmd,
                staging.handle,
                image.handle,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
            );
        }
        render::transition(&self.gpu, cmd, image.handle, dst, sampled);
        let submitted =
            render::end(&self.gpu, cmd).and_then(|()| self.gpu.submit(cmd, None, None))?;
        self.gpu.wait(submitted)?;
        // The next draw_view wait uses self.submitted; keep it current.
        self.submitted = submitted;
        // SAFETY: The copy has finished, so the staging buffer can drop.
        drop(staging);
        Ok(image)
    }
}

impl Drop for Scene3d {
    fn drop(&mut self) {
        let _ = self.gpu.wait(self.submitted);
        self.gpu.free_commands(&[self.commands]);
        // SAFETY: Device is idle and these objects are destroyed once.
        unsafe {
            self.gpu.raw.destroy_pipeline(self.mesh_pipeline, None);
            self.gpu.raw.destroy_pipeline(self.line_pipeline, None);
            self.gpu.raw.destroy_pipeline_layout(self.layout, None);
            self.gpu.raw.destroy_descriptor_pool(self.pool, None);
            self.gpu
                .raw
                .destroy_descriptor_set_layout(self.set_layout, None);
            self.gpu.raw.destroy_sampler(self.sampler, None);
        }
    }
}

fn create_pipeline(
    gpu: &Gpu,
    layout: vk::PipelineLayout,
    vert: &[u8],
    frag: &[u8],
    textured: bool,
    topology: vk::PrimitiveTopology,
) -> Result<vk::Pipeline, VulkanError> {
    let vert_mod = shader_module(gpu, vert)?;
    let frag_mod = shader_module(gpu, frag)?;
    let stages = [
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(vert_mod)
            .name(c"main"),
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::FRAGMENT)
            .module(frag_mod)
            .name(c"main"),
    ];
    let binding = vk::VertexInputBindingDescription::default()
        .binding(0)
        .stride(32)
        .input_rate(vk::VertexInputRate::VERTEX);
    let attrs = [
        vk::VertexInputAttributeDescription::default()
            .location(0)
            .binding(0)
            .format(vk::Format::R32G32B32_SFLOAT)
            .offset(0),
        vk::VertexInputAttributeDescription::default()
            .location(1)
            .binding(0)
            .format(vk::Format::R32G32B32_SFLOAT)
            .offset(12),
        vk::VertexInputAttributeDescription::default()
            .location(2)
            .binding(0)
            .format(vk::Format::R32G32_SFLOAT)
            .offset(24),
    ];
    let attr_count = if textured { 3 } else { 1 };
    let vertex = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(std::slice::from_ref(&binding))
        .vertex_attribute_descriptions(&attrs[..attr_count]);
    let input = vk::PipelineInputAssemblyStateCreateInfo::default().topology(topology);
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let depth = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(true)
        .depth_write_enable(true)
        .depth_compare_op(vk::CompareOp::LESS);
    let blend_attach = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::ONE)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attach);
    let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
    let color_formats = [COLOR_FORMAT];
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(&color_formats)
        .depth_attachment_format(DEPTH_FORMAT);
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex)
        .input_assembly_state(&input)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .depth_stencil_state(&depth)
        .color_blend_state(&blend)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut rendering);
    // SAFETY: The layout and shader modules are valid, and dynamic rendering is enabled.
    let pipeline = unsafe {
        gpu.raw
            .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
            .map_err(|(_, e)| e)
    }
    .ctx("vkCreateGraphicsPipelines");
    // SAFETY: Pipeline creation copied the modules.
    unsafe {
        gpu.raw.destroy_shader_module(vert_mod, None);
        gpu.raw.destroy_shader_module(frag_mod, None);
    }
    pipeline.map(|p| p[0])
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

fn scene_uniform(view: &ViewportDraw, size: PhysicalSize) -> SceneUniform {
    let aspect = size.width as f32 / size.height.max(1) as f32;
    let view_m = look_at(view.camera);
    let mut proj = projection(view.camera.projection, aspect);
    // Vulkan clip space has +Y down.
    proj.y_axis.y *= -1.0;
    let model = Mat4::IDENTITY;
    let mvp = proj * view_m * model;
    let albedo = view.model.albedo.to_f32();
    SceneUniform {
        mvp: mvp.to_cols_array_2d(),
        model: model.to_cols_array_2d(),
        key_dir: Vec4::from((Vec3::from_array(view.lighting.key_dir), 0.0)).to_array(),
        fill_dir: Vec4::from((Vec3::from_array(view.lighting.fill_dir), 0.0)).to_array(),
        albedo,
        params: [
            view.lighting.ambient,
            if view.model.map.is_some() { 1.0 } else { 0.0 },
            if view.mode == ShadeMode::Flat {
                1.0
            } else {
                0.0
            },
            0.0,
        ],
    }
}

fn look_at(camera: Camera) -> Mat4 {
    Mat4::look_at_rh(
        Vec3::from_array(camera.eye),
        Vec3::from_array(camera.target),
        Vec3::from_array(camera.up),
    )
}

fn projection(projection: Projection, aspect: f32) -> Mat4 {
    match projection {
        Projection::Perspective { fov_y, near, far } => Mat4::perspective_rh(
            fov_y.max(0.1),
            aspect.max(0.1),
            near.max(0.01),
            far.max(near + 0.1),
        ),
        Projection::Orthographic { height, near, far } => {
            let h = height.max(0.01);
            let w = h * aspect.max(0.1);
            Mat4::orthographic_rh(-w * 0.5, w * 0.5, -h * 0.5, h * 0.5, near, far)
        }
    }
}

fn bytes_of(uniform: &SceneUniform) -> &[u8] {
    // SAFETY: `SceneUniform` is `repr(C)` and contains only `f32` fields, so
    // its bytes are a valid immutable slice for the lifetime of `uniform`.
    unsafe {
        std::slice::from_raw_parts(
            (uniform as *const SceneUniform).cast::<u8>(),
            std::mem::size_of::<SceneUniform>(),
        )
    }
}

fn transition_depth(
    gpu: &Gpu,
    commands: vk::CommandBuffer,
    image: vk::Image,
    from: State,
    to: State,
) {
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::DEPTH,
        ..crate::render::COLOR_RANGE
    };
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
        .subresource_range(range)];
    let dependency = vk::DependencyInfo::default().image_memory_barriers(&barriers);
    // SAFETY: `commands` is recording and `image` is a live depth image.
    unsafe { gpu.raw.cmd_pipeline_barrier2(commands, &dependency) };
}
