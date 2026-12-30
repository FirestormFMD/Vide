use std::ffi::{CStr, FromBytesUntilNulError};
use std::fmt;

use ash::{khr::swapchain, vk};

use crate::instance::{Instance, has_extension, version_string};
use crate::{VkContext, VulkanError};

/// Which GPU to choose when more than one is suitable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PowerPreference {
    /// Prefer an integrated GPU to save power. This is the default.
    #[default]
    LowPower,
    /// Prefer a discrete GPU.
    HighPerformance,
}

/// The kind of a Vulkan device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AdapterKind {
    /// A GPU built into the processor.
    Integrated,
    /// A separate graphics card.
    Discrete,
    /// A GPU exposed by a virtual machine.
    Virtual,
    /// A software renderer running on the CPU, such as lavapipe.
    Software,
    /// Anything else.
    Other,
}

impl AdapterKind {
    fn rank(self, preference: PowerPreference) -> u8 {
        match (self, preference) {
            (Self::Integrated, PowerPreference::LowPower)
            | (Self::Discrete, PowerPreference::HighPerformance) => 0,
            (Self::Integrated | Self::Discrete, _) => 1,
            (Self::Virtual, _) => 2,
            (Self::Other, _) => 3,
            (Self::Software, _) => 4,
        }
    }
}

/// Descriptor indexing support relevant to Vide's texture array.
///
/// Every feature except `variable_count` is required. Vulkan guarantees all
/// of them together on any device that reports `descriptorIndexing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DescriptorIndexing {
    /// `shaderSampledImageArrayNonUniformIndexing`.
    pub non_uniform_sampled_images: bool,
    /// `runtimeDescriptorArray`.
    pub runtime_array: bool,
    /// `descriptorBindingPartiallyBound`.
    pub partially_bound: bool,
    /// `descriptorBindingVariableDescriptorCount`.
    pub variable_count: bool,
    /// `descriptorBindingSampledImageUpdateAfterBind`.
    pub update_after_bind: bool,
    /// `descriptorBindingUpdateUnusedWhilePending`.
    pub update_unused_while_pending: bool,
    /// `maxPerStageDescriptorSampledImages`.
    pub max_sampled_images: u32,
    /// `maxPerStageDescriptorUpdateAfterBindSampledImages`.
    pub max_update_after_bind_sampled_images: u32,
}

impl DescriptorIndexing {
    fn missing(&self) -> Vec<&'static str> {
        [
            (
                self.non_uniform_sampled_images,
                "shaderSampledImageArrayNonUniformIndexing",
            ),
            (self.runtime_array, "runtimeDescriptorArray"),
            (self.partially_bound, "descriptorBindingPartiallyBound"),
            (
                self.update_after_bind,
                "descriptorBindingSampledImageUpdateAfterBind",
            ),
            (
                self.update_unused_while_pending,
                "descriptorBindingUpdateUnusedWhilePending",
            ),
        ]
        .into_iter()
        .filter_map(|(present, name)| (!present).then_some(name))
        .collect()
    }
}

/// Describes one Vulkan device.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AdapterInfo {
    /// Device name reported by the driver.
    pub name: String,
    /// Kind of device.
    pub kind: AdapterKind,
    /// Highest Vulkan version the device supports, as `major.minor.patch`.
    pub vulkan_version: String,
    /// Driver name and version.
    pub driver: String,
    /// Largest supported width or height of a 2D image.
    pub max_texture_size: u32,
    /// Descriptor indexing support.
    pub descriptor_indexing: DescriptorIndexing,
    /// Requirements this device does not meet. Empty when it is usable.
    pub missing: Vec<String>,
}

impl AdapterInfo {
    /// Returns `true` if Vide can render with this device.
    pub fn is_supported(&self) -> bool {
        self.missing.is_empty()
    }
}

impl fmt::Display for AdapterInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({:?}, Vulkan {}, {})",
            self.name, self.kind, self.vulkan_version, self.driver
        )
    }
}

pub(crate) struct Candidate {
    pub device: vk::PhysicalDevice,
    pub queue_family: u32,
    pub info: AdapterInfo,
}

fn text(value: Result<&CStr, FromBytesUntilNulError>) -> String {
    value
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(crate) fn enumerate(
    instance: &Instance,
    surface: Option<vk::SurfaceKHR>,
) -> Result<Vec<Candidate>, VulkanError> {
    // SAFETY: `instance` is alive.
    let devices = match unsafe { instance.raw.enumerate_physical_devices() } {
        // Some drivers, KosmicKrisp among them, report this when the machine
        // has no GPU they support.
        Err(vk::Result::ERROR_INITIALIZATION_FAILED) => {
            return Err(VulkanError::NoSuitableDevice(
                "the Vulkan driver found no GPU it can use".into(),
            ));
        }
        other => other.ctx("vkEnumeratePhysicalDevices")?,
    };
    devices
        .into_iter()
        .map(|device| inspect(instance, device, surface))
        .collect()
}

fn inspect(
    instance: &Instance,
    device: vk::PhysicalDevice,
    surface: Option<vk::SurfaceKHR>,
) -> Result<Candidate, VulkanError> {
    // SAFETY: `device` was enumerated from this instance.
    let props = unsafe { instance.raw.get_physical_device_properties(device) };
    let mut info = AdapterInfo {
        name: text(props.device_name_as_c_str()),
        kind: match props.device_type {
            vk::PhysicalDeviceType::INTEGRATED_GPU => AdapterKind::Integrated,
            vk::PhysicalDeviceType::DISCRETE_GPU => AdapterKind::Discrete,
            vk::PhysicalDeviceType::VIRTUAL_GPU => AdapterKind::Virtual,
            vk::PhysicalDeviceType::CPU => AdapterKind::Software,
            _ => AdapterKind::Other,
        },
        vulkan_version: version_string(props.api_version),
        driver: "unknown driver".into(),
        max_texture_size: props.limits.max_image_dimension2_d,
        descriptor_indexing: DescriptorIndexing::default(),
        missing: Vec::new(),
    };

    // The 1.2 and 1.3 query structs are only valid on devices that new.
    if props.api_version < vk::API_VERSION_1_3 {
        info.missing.push("Vulkan 1.3".into());
        return Ok(Candidate {
            device,
            queue_family: 0,
            info,
        });
    }

    let mut props12 = vk::PhysicalDeviceVulkan12Properties::default();
    let mut f12 = vk::PhysicalDeviceVulkan12Features::default();
    let mut f13 = vk::PhysicalDeviceVulkan13Features::default();
    // SAFETY: `device` supports Vulkan 1.3 and both chains are well formed.
    let (extensions, families) = unsafe {
        let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut props12);
        instance
            .raw
            .get_physical_device_properties2(device, &mut props2);
        let mut features2 = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut f12)
            .push_next(&mut f13);
        instance
            .raw
            .get_physical_device_features2(device, &mut features2);
        (
            instance
                .raw
                .enumerate_device_extension_properties(device)
                .ctx("vkEnumerateDeviceExtensionProperties")?,
            instance
                .raw
                .get_physical_device_queue_family_properties(device),
        )
    };

    info.driver = format!(
        "{} {}",
        text(props12.driver_name_as_c_str()),
        text(props12.driver_info_as_c_str())
    )
    .trim()
    .to_owned();
    let on = |flag: vk::Bool32| flag == vk::TRUE;
    info.descriptor_indexing = DescriptorIndexing {
        non_uniform_sampled_images: on(f12.shader_sampled_image_array_non_uniform_indexing),
        runtime_array: on(f12.runtime_descriptor_array),
        partially_bound: on(f12.descriptor_binding_partially_bound),
        variable_count: on(f12.descriptor_binding_variable_descriptor_count),
        update_after_bind: on(f12.descriptor_binding_sampled_image_update_after_bind),
        update_unused_while_pending: on(f12.descriptor_binding_update_unused_while_pending),
        max_sampled_images: props.limits.max_per_stage_descriptor_sampled_images,
        max_update_after_bind_sampled_images: props12
            .max_per_stage_descriptor_update_after_bind_sampled_images,
    };

    for (flag, name) in [
        (f13.dynamic_rendering, "dynamicRendering"),
        (f13.synchronization2, "synchronization2"),
        (f12.timeline_semaphore, "timelineSemaphore"),
    ] {
        if !on(flag) {
            info.missing.push(name.into());
        }
    }
    info.missing.extend(
        info.descriptor_indexing
            .missing()
            .into_iter()
            .map(String::from),
    );
    if has_extension(&extensions, c"VK_KHR_portability_subset") {
        info.missing.push("a conformant Vulkan driver".into());
    }

    let mut present_to = None;
    if let (Some(surface), Some(loader)) = (surface, &instance.surface) {
        if has_extension(&extensions, swapchain::NAME) {
            present_to = Some((surface, loader));
        } else {
            info.missing.push("VK_KHR_swapchain".into());
        }
    }

    let mut queue_family = None;
    for (index, family) in families.iter().enumerate() {
        if !family.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
            continue;
        }
        let index = index as u32;
        if let Some((surface, loader)) = present_to {
            // SAFETY: `surface` belongs to this instance and `index` is a
            // valid queue family.
            let supported =
                unsafe { loader.get_physical_device_surface_support(device, index, surface) }
                    .ctx("vkGetPhysicalDeviceSurfaceSupportKHR")?;
            if !supported {
                continue;
            }
        }
        queue_family = Some(index);
        break;
    }
    if queue_family.is_none() {
        info.missing.push(if present_to.is_some() {
            "a graphics queue that can present to the window".into()
        } else {
            "a graphics queue".into()
        });
    }

    Ok(Candidate {
        device,
        queue_family: queue_family.unwrap_or(0),
        info,
    })
}

pub(crate) fn select(
    candidates: Vec<Candidate>,
    preference: PowerPreference,
) -> Result<Candidate, VulkanError> {
    if candidates.is_empty() {
        return Err(VulkanError::NoSuitableDevice(
            "the Vulkan loader reported no devices".into(),
        ));
    }
    let rejected = candidates
        .iter()
        .filter(|c| !c.info.is_supported())
        .map(|c| format!("{} lacks {}", c.info.name, c.info.missing.join(", ")))
        .collect::<Vec<_>>()
        .join("; ");
    // `min_by_key` keeps the driver's order among equals.
    candidates
        .into_iter()
        .filter(|c| c.info.is_supported())
        .min_by_key(|c| c.info.kind.rank(preference))
        .ok_or(VulkanError::NoSuitableDevice(rejected))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(name: &str, kind: AdapterKind, ok: bool) -> Candidate {
        Candidate {
            device: vk::PhysicalDevice::null(),
            queue_family: 0,
            info: AdapterInfo {
                name: name.into(),
                kind,
                vulkan_version: "1.3.0".into(),
                driver: String::new(),
                max_texture_size: 4096,
                descriptor_indexing: DescriptorIndexing::default(),
                missing: if ok {
                    vec![]
                } else {
                    vec!["Vulkan 1.3".into()]
                },
            },
        }
    }

    fn pick(preference: PowerPreference) -> String {
        let list = vec![
            candidate("cpu", AdapterKind::Software, true),
            candidate("dgpu", AdapterKind::Discrete, true),
            candidate("igpu", AdapterKind::Integrated, true),
        ];
        select(list, preference).unwrap().info.name
    }

    #[test]
    fn honors_power_preference() {
        assert_eq!(pick(PowerPreference::default()), "igpu");
        assert_eq!(pick(PowerPreference::HighPerformance), "dgpu");
    }

    #[test]
    fn falls_back_to_software() {
        let list = vec![
            candidate("old", AdapterKind::Integrated, false),
            candidate("cpu", AdapterKind::Software, true),
        ];
        assert_eq!(
            select(list, PowerPreference::LowPower).unwrap().info.name,
            "cpu"
        );
    }

    #[test]
    fn explains_rejections() {
        let list = vec![candidate("old", AdapterKind::Integrated, false)];
        let err = select(list, PowerPreference::LowPower).err().unwrap();
        assert!(err.is_unsupported());
        assert!(err.to_string().contains("old lacks Vulkan 1.3"));
    }

    #[test]
    fn requires_core_descriptor_indexing() {
        assert_eq!(DescriptorIndexing::default().missing().len(), 5);
    }
}
