use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::rc::Rc;

use ash::{khr::swapchain, vk};
use gpu_allocator::AllocationSizes;
use gpu_allocator::vulkan::{Allocator, AllocatorCreateDesc};

use crate::adapter::{self, AdapterInfo};
use crate::instance::Instance;
use crate::resources::Retired;
use crate::{RendererConfig, VkContext, VulkanError};

/// The logical device and everything shared by all render targets.
pub(crate) struct Gpu {
    pub raw: ash::Device,
    pub physical: vk::PhysicalDevice,
    pub queue: vk::Queue,
    pub queue_family: u32,
    pub swapchain: Option<swapchain::Device>,
    pub info: AdapterInfo,
    pub properties: vk::PhysicalDeviceProperties,
    /// Number of combined image samplers one update-after-bind set can hold.
    pub texture_slots: u32,
    pub allocator: RefCell<ManuallyDrop<Allocator>>,
    command_pool: vk::CommandPool,
    /// One timeline semaphore counts every submission on the queue.
    timeline: vk::Semaphore,
    submitted: Cell<u64>,
    retired: RefCell<Vec<(u64, Retired)>>,
    pub instance: Rc<Instance>,
}

impl Gpu {
    pub fn new(
        instance: Rc<Instance>,
        config: &RendererConfig,
        surface: Option<vk::SurfaceKHR>,
    ) -> Result<Self, VulkanError> {
        let chosen = adapter::select(
            adapter::enumerate(&instance, surface)?,
            config.power_preference,
        )?;
        tracing::info!("using {}", chosen.info);

        let priorities = [1.0];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(chosen.queue_family)
            .queue_priorities(&priorities)];
        let mut extensions = Vec::new();
        if surface.is_some() {
            extensions.push(swapchain::NAME.as_ptr());
        }
        let mut f12 = vk::PhysicalDeviceVulkan12Features::default()
            .timeline_semaphore(true)
            .shader_sampled_image_array_non_uniform_indexing(true)
            .runtime_descriptor_array(true)
            .descriptor_binding_partially_bound(true)
            .descriptor_binding_sampled_image_update_after_bind(true)
            .descriptor_binding_update_unused_while_pending(true);
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(true)
            .synchronization2(true);
        let create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&extensions)
            .push_next(&mut f12)
            .push_next(&mut f13);

        // SAFETY: `adapter::select` verified every requested feature and
        // extension, and the queue family exists.
        let (raw, queue) = unsafe {
            let raw = instance
                .raw
                .create_device(chosen.device, &create_info, None)
                .ctx("vkCreateDevice")?;
            let queue = raw.get_device_queue(chosen.queue_family, 0);
            (raw, queue)
        };

        const MB: u64 = 1024 * 1024;
        let allocator = Allocator::new(&AllocatorCreateDesc {
            instance: instance.raw.clone(),
            device: raw.clone(),
            physical_device: chosen.device,
            debug_settings: Default::default(),
            buffer_device_address: false,
            // The defaults reserve hundreds of megabytes, far above the
            // budget for a simple window.
            allocation_sizes: AllocationSizes::new(8 * MB, 4 * MB)
                .with_max_device_memblock_size(64 * MB)
                .with_max_host_memblock_size(32 * MB),
        })
        .map_err(|e| {
            // SAFETY: The device has no children yet.
            unsafe { raw.destroy_device(None) };
            VulkanError::Allocation(e.to_string())
        })?;

        let mut props12 = vk::PhysicalDeviceVulkan12Properties::default();
        // SAFETY: The chosen device supports Vulkan 1.3.
        let properties = unsafe {
            let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut props12);
            instance
                .raw
                .get_physical_device_properties2(chosen.device, &mut props2);
            props2.properties
        };
        let texture_slots = [
            props12.max_per_stage_descriptor_update_after_bind_sampled_images,
            props12.max_per_stage_descriptor_update_after_bind_samplers,
            props12.max_descriptor_set_update_after_bind_sampled_images,
            props12.max_descriptor_set_update_after_bind_samplers,
            props12.max_update_after_bind_descriptors_in_all_pools,
            // Leave room for the storage buffers and the color attachment.
            props12
                .max_per_stage_update_after_bind_resources
                .saturating_sub(8),
        ]
        .into_iter()
        .min()
        .unwrap_or(0)
        .max(1);

        let mut gpu = Self {
            properties,
            texture_slots,
            swapchain: surface.map(|_| swapchain::Device::new(&instance.raw, &raw)),
            raw,
            physical: chosen.device,
            queue,
            queue_family: chosen.queue_family,
            info: chosen.info,
            allocator: RefCell::new(ManuallyDrop::new(allocator)),
            command_pool: vk::CommandPool::null(),
            timeline: vk::Semaphore::null(),
            submitted: Cell::new(0),
            retired: RefCell::default(),
            instance,
        };

        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(gpu.queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let mut timeline_type = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(0);
        let semaphore_info = vk::SemaphoreCreateInfo::default().push_next(&mut timeline_type);
        // SAFETY: The device is alive and the create infos are valid. On
        // error `Drop` cleans up; destroying null handles is a no-op.
        unsafe {
            gpu.command_pool = gpu
                .raw
                .create_command_pool(&pool_info, None)
                .ctx("vkCreateCommandPool")?;
            gpu.timeline = gpu
                .raw
                .create_semaphore(&semaphore_info, None)
                .ctx("vkCreateSemaphore")?;
        }
        Ok(gpu)
    }

    pub fn allocate_commands(&self, count: u32) -> Result<Vec<vk::CommandBuffer>, VulkanError> {
        let info = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(count);
        // SAFETY: The pool is alive and `Gpu` is confined to one thread.
        unsafe { self.raw.allocate_command_buffers(&info) }.ctx("vkAllocateCommandBuffers")
    }

    /// Frees command buffers that are no longer executing.
    pub fn free_commands(&self, commands: &[vk::CommandBuffer]) {
        // SAFETY: Callers wait for their submissions first, and the buffers
        // came from this pool.
        unsafe { self.raw.free_command_buffers(self.command_pool, commands) };
    }

    /// Submits one command buffer and returns the timeline value signaled
    /// when it completes.
    pub fn submit(
        &self,
        commands: vk::CommandBuffer,
        wait: Option<vk::Semaphore>,
        signal: Option<vk::Semaphore>,
    ) -> Result<u64, VulkanError> {
        let value = self.submitted.get() + 1;
        let waits: Vec<_> = wait
            .into_iter()
            .map(|s| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(s)
                    .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            })
            .collect();
        let mut signals = vec![
            vk::SemaphoreSubmitInfo::default()
                .semaphore(self.timeline)
                .value(value)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        ];
        signals.extend(signal.map(|s| {
            vk::SemaphoreSubmitInfo::default()
                .semaphore(s)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        }));
        let buffers = [vk::CommandBufferSubmitInfo::default().command_buffer(commands)];
        let submit = vk::SubmitInfo2::default()
            .wait_semaphore_infos(&waits)
            .command_buffer_infos(&buffers)
            .signal_semaphore_infos(&signals);
        // SAFETY: `commands` is fully recorded, the semaphores belong to this
        // device, timeline values only increase, and `Gpu` is single-threaded
        // so queue access is externally synchronized.
        unsafe {
            self.raw
                .queue_submit2(self.queue, &[submit], vk::Fence::null())
        }
        .ctx("vkQueueSubmit2")?;
        self.submitted.set(value);
        self.collect_retired();
        Ok(value)
    }

    /// Returns the timeline value of the latest submission.
    pub fn submitted(&self) -> u64 {
        self.submitted.get()
    }

    /// Blocks until the submission identified by `value` has finished.
    pub fn wait(&self, value: u64) -> Result<(), VulkanError> {
        if value == 0 {
            return Ok(());
        }
        let semaphores = [self.timeline];
        let values = [value];
        let info = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);
        // SAFETY: `self.timeline` is a live timeline semaphore and `value`
        // was already submitted.
        unsafe { self.raw.wait_semaphores(&info, u64::MAX) }.ctx("vkWaitSemaphores")
    }

    pub fn wait_idle(&self) -> Result<(), VulkanError> {
        // SAFETY: The device is alive and used from one thread only.
        let result = unsafe { self.raw.device_wait_idle() }.ctx("vkDeviceWaitIdle");
        self.collect_retired();
        result
    }

    /// Destroys `resource` once all work submitted so far has finished.
    pub fn retire(&self, resource: Retired) {
        self.retired
            .borrow_mut()
            .push((self.submitted.get(), resource));
        self.collect_retired();
    }

    fn collect_retired(&self) {
        let mut retired = self.retired.borrow_mut();
        if retired.is_empty() {
            return;
        }
        // SAFETY: `self.timeline` is a live timeline semaphore.
        let Ok(done) = (unsafe { self.raw.get_semaphore_counter_value(self.timeline) }) else {
            return;
        };
        let (ready, pending) = retired.drain(..).partition(|(value, _)| *value <= done);
        *retired = pending;
        let ready: Vec<(u64, Retired)> = ready;
        for (_, resource) in ready {
            resource.destroy(self);
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: All targets hold an `Rc<Gpu>`, so none remain. After the
        // wait nothing is in use, and the allocator is never touched again.
        unsafe {
            let _ = self.raw.device_wait_idle();
            for (_, resource) in std::mem::take(self.retired.get_mut()) {
                resource.destroy(self);
            }
            ManuallyDrop::drop(self.allocator.get_mut());
            self.raw.destroy_semaphore(self.timeline, None);
            self.raw.destroy_command_pool(self.command_pool, None);
            self.raw.destroy_device(None);
        }
    }
}
