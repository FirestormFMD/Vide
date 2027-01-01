use std::rc::Rc;

use ash::vk;
use gpu_allocator::MemoryLocation;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc, AllocationScheme};
use vide_scene::PhysicalSize;

use crate::device::Gpu;
use crate::render::COLOR_RANGE;
use crate::{VkContext, VulkanError};

/// GPU objects waiting for the work that used them to finish.
pub(crate) enum Retired {
    Image {
        image: vk::Image,
        view: vk::ImageView,
        allocation: Allocation,
    },
    Buffer {
        buffer: vk::Buffer,
        allocation: Allocation,
    },
}

impl Retired {
    pub fn destroy(self, gpu: &Gpu) {
        // SAFETY: Called only after every submission that could use these
        // objects has completed, and each object is destroyed once.
        let allocation = unsafe {
            match self {
                Self::Image {
                    image,
                    view,
                    allocation,
                } => {
                    gpu.raw.destroy_image_view(view, None);
                    gpu.raw.destroy_image(image, None);
                    allocation
                }
                Self::Buffer { buffer, allocation } => {
                    gpu.raw.destroy_buffer(buffer, None);
                    allocation
                }
            }
        };
        free(gpu, allocation);
    }
}

fn allocate(
    gpu: &Gpu,
    name: &str,
    requirements: vk::MemoryRequirements,
    location: MemoryLocation,
    linear: bool,
) -> Result<Allocation, VulkanError> {
    gpu.allocator
        .borrow_mut()
        .allocate(&AllocationCreateDesc {
            name,
            requirements,
            location,
            linear,
            allocation_scheme: AllocationScheme::GpuAllocatorManaged,
        })
        .map_err(|e| VulkanError::Allocation(e.to_string()))
}

fn free(gpu: &Gpu, allocation: Allocation) {
    if let Err(e) = gpu.allocator.borrow_mut().free(allocation) {
        tracing::warn!("could not free GPU memory: {e}");
    }
}

pub(crate) fn create_view(
    gpu: &Gpu,
    image: vk::Image,
    format: vk::Format,
) -> Result<vk::ImageView, VulkanError> {
    create_view_aspect(gpu, image, format, vk::ImageAspectFlags::COLOR)
}

pub(crate) fn create_view_aspect(
    gpu: &Gpu,
    image: vk::Image,
    format: vk::Format,
    aspect: vk::ImageAspectFlags,
) -> Result<vk::ImageView, VulkanError> {
    let range = vk::ImageSubresourceRange {
        aspect_mask: aspect,
        ..COLOR_RANGE
    };
    let info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(range);
    // SAFETY: `image` is a live 2D color image of `format` on this device.
    unsafe { gpu.raw.create_image_view(&info, None) }.ctx("vkCreateImageView")
}

/// An owned 2D color image with its view.
pub(crate) struct Image {
    gpu: Rc<Gpu>,
    pub handle: vk::Image,
    pub view: vk::ImageView,
    allocation: Allocation,
}

impl Image {
    pub fn new(
        gpu: &Rc<Gpu>,
        size: PhysicalSize,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
    ) -> Result<Self, VulkanError> {
        Self::new_aspect(gpu, size, format, usage, vk::ImageAspectFlags::COLOR)
    }

    /// Creates an image whose view uses `aspect`.
    pub fn new_aspect(
        gpu: &Rc<Gpu>,
        size: PhysicalSize,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<Self, VulkanError> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: size.width,
                height: size.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // SAFETY: Callers validate `size` against device limits.
        let handle = unsafe { gpu.raw.create_image(&info, None) }.ctx("vkCreateImage")?;
        // SAFETY: `handle` was just created on this device.
        let requirements = unsafe { gpu.raw.get_image_memory_requirements(handle) };
        let allocation = match allocate(gpu, "image", requirements, MemoryLocation::GpuOnly, false)
        {
            Ok(allocation) => allocation,
            Err(e) => {
                // SAFETY: The image was never used.
                unsafe { gpu.raw.destroy_image(handle, None) };
                return Err(e);
            }
        };
        let mut image = Self {
            gpu: gpu.clone(),
            handle,
            view: vk::ImageView::null(),
            allocation,
        };
        // SAFETY: The allocation satisfies the image's requirements and is
        // kept until the image is destroyed.
        unsafe {
            gpu.raw
                .bind_image_memory(handle, image.allocation.memory(), image.allocation.offset())
        }
        .ctx("vkBindImageMemory")?;
        image.view = create_view_aspect(gpu, handle, format, aspect)?;
        Ok(image)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        self.gpu.retire(Retired::Image {
            image: self.handle,
            view: self.view,
            allocation: std::mem::take(&mut self.allocation),
        });
    }
}

/// An owned, persistently mapped buffer shared between CPU and GPU.
pub(crate) struct Buffer {
    gpu: Rc<Gpu>,
    pub handle: vk::Buffer,
    pub len: usize,
    allocation: Allocation,
}

impl Buffer {
    /// Creates a buffer for reading GPU results.
    pub fn readback(gpu: &Rc<Gpu>, len: usize) -> Result<Self, VulkanError> {
        Self::new(
            gpu,
            len,
            vk::BufferUsageFlags::TRANSFER_DST,
            MemoryLocation::GpuToCpu,
        )
    }

    /// Creates a buffer the CPU fills and the GPU reads.
    pub fn upload(
        gpu: &Rc<Gpu>,
        len: usize,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, VulkanError> {
        Self::new(gpu, len, usage, MemoryLocation::CpuToGpu)
    }

    fn new(
        gpu: &Rc<Gpu>,
        len: usize,
        usage: vk::BufferUsageFlags,
        location: MemoryLocation,
    ) -> Result<Self, VulkanError> {
        let info = vk::BufferCreateInfo::default()
            .size(len as u64)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: `len` is nonzero and the device is alive.
        let handle = unsafe { gpu.raw.create_buffer(&info, None) }.ctx("vkCreateBuffer")?;
        // SAFETY: `handle` was just created on this device.
        let requirements = unsafe { gpu.raw.get_buffer_memory_requirements(handle) };
        let allocation = match allocate(gpu, "buffer", requirements, location, true) {
            Ok(allocation) => allocation,
            Err(e) => {
                // SAFETY: The buffer was never used.
                unsafe { gpu.raw.destroy_buffer(handle, None) };
                return Err(e);
            }
        };
        let buffer = Self {
            gpu: gpu.clone(),
            handle,
            len,
            allocation,
        };
        // SAFETY: The allocation satisfies the buffer's requirements and is
        // kept until the buffer is destroyed.
        unsafe {
            gpu.raw.bind_buffer_memory(
                handle,
                buffer.allocation.memory(),
                buffer.allocation.offset(),
            )
        }
        .ctx("vkBindBufferMemory")?;
        Ok(buffer)
    }

    /// Copies out the contents. The caller must have waited for the GPU.
    pub fn read(&self) -> Result<Vec<u8>, VulkanError> {
        self.allocation
            .mapped_slice()
            .and_then(|bytes| bytes.get(..self.len))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| VulkanError::Allocation("readback memory is not mapped".into()))
    }

    /// Copies `bytes` in at `offset`. The GPU must not be using the buffer.
    pub fn write(&mut self, offset: usize, bytes: &[u8]) -> Result<(), VulkanError> {
        let len = self.len;
        self.allocation
            .mapped_slice_mut()
            .and_then(|dst| dst.get_mut(..len)?.get_mut(offset..offset + bytes.len()))
            .ok_or_else(|| VulkanError::Allocation("buffer write out of range".into()))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.gpu.retire(Retired::Buffer {
            buffer: self.handle,
            allocation: std::mem::take(&mut self.allocation),
        });
    }
}
