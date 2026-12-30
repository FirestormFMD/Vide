use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::{Arc, Mutex, PoisonError};

use ash::{ext::debug_utils, khr::surface, vk};
use raw_window_handle::HasDisplayHandle;
use vide_platform::Window;

use crate::{RendererConfig, VkContext, VulkanError};

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
const LAYER_SETTINGS: &CStr = c"VK_EXT_layer_settings";
const VALIDATION_FEATURES: &CStr = c"VK_EXT_validation_features";

/// Controls the Khronos validation layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validation {
    /// Never enable validation.
    Off,
    /// Enable validation when the layer is installed.
    IfAvailable,
    /// Enable core and synchronization validation, and fail if the layer is
    /// missing. Intended for tests.
    Required,
}

impl Default for Validation {
    /// [`IfAvailable`](Self::IfAvailable) in debug builds and
    /// [`Off`](Self::Off) in release builds.
    fn default() -> Self {
        if cfg!(debug_assertions) {
            Self::IfAvailable
        } else {
            Self::Off
        }
    }
}

/// Collects errors reported by the validation layer.
#[derive(Clone, Debug, Default)]
pub struct ValidationLog {
    inner: Arc<LogInner>,
}

#[derive(Debug, Default)]
struct LogInner {
    enabled: bool,
    errors: Mutex<Vec<String>>,
}

impl ValidationLog {
    /// Returns `true` if the validation layer was enabled.
    pub fn is_enabled(&self) -> bool {
        self.inner.enabled
    }

    /// Returns every validation error recorded so far.
    pub fn errors(&self) -> Vec<String> {
        self.inner
            .errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

unsafe extern "system" fn debug_callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    types: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    user_data: *mut c_void,
) -> vk::Bool32 {
    // SAFETY: Vulkan passes a valid callback struct, and `user_data` points
    // at the `LogInner` that `Instance` keeps alive until after the instance
    // is destroyed.
    let (message, log) = unsafe {
        let message = data
            .as_ref()
            .and_then(|d| d.message_as_c_str())
            .map(|m| m.to_string_lossy().into_owned())
            .unwrap_or_default();
        (message, &*user_data.cast::<LogInner>())
    };
    if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        tracing::error!(target: "vulkan", "{message}");
        // Loader complaints about unrelated drivers arrive as GENERAL
        // messages; only validation failures count against the renderer.
        if types.contains(vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION) {
            log.errors
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(message);
        }
    } else {
        tracing::warn!(target: "vulkan", "{message}");
    }
    vk::FALSE
}

pub(crate) struct Instance {
    pub entry: ash::Entry,
    pub raw: ash::Instance,
    pub surface: Option<surface::Instance>,
    debug: Option<(debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
    pub log: ValidationLog,
}

fn load_entry() -> Result<ash::Entry, VulkanError> {
    let mut failures = Vec::new();
    for path in vide_platform::vulkan_loader_candidates() {
        // SAFETY: The candidate paths name the Vulkan loader. `Instance`
        // owns the entry and destroys the instance before dropping it.
        match unsafe { ash::Entry::load_from(&path) } {
            Ok(entry) => {
                tracing::debug!(path = %path.display(), "loaded Vulkan loader");
                return Ok(entry);
            }
            Err(e) => failures.push(format!("{}: {e}", path.display())),
        }
    }
    Err(VulkanError::LoaderUnavailable(failures.join("; ")))
}

pub(crate) fn has_extension(list: &[vk::ExtensionProperties], name: &CStr) -> bool {
    list.iter()
        .any(|ext| ext.extension_name_as_c_str().is_ok_and(|n| n == name))
}

pub(crate) fn version_string(version: u32) -> String {
    format!(
        "{}.{}.{}",
        vk::api_version_major(version),
        vk::api_version_minor(version),
        vk::api_version_patch(version)
    )
}

impl Instance {
    pub fn new(config: &RendererConfig, window: Option<&Window>) -> Result<Self, VulkanError> {
        let entry = load_entry()?;

        // SAFETY: `entry` is a loaded Vulkan loader.
        let version = unsafe { entry.try_enumerate_instance_version() }
            .ctx("vkEnumerateInstanceVersion")?
            .unwrap_or(vk::API_VERSION_1_0);
        if version < vk::API_VERSION_1_3 {
            return Err(VulkanError::LoaderTooOld(version_string(version)));
        }

        // SAFETY: `entry` is a loaded Vulkan loader.
        let available = unsafe { entry.enumerate_instance_extension_properties(None) }
            .ctx("vkEnumerateInstanceExtensionProperties")?;

        // `VK_KHR_portability_enumeration` is deliberately left off, which
        // hides non-conformant drivers such as MoltenVK.
        let mut extensions: Vec<*const c_char> = Vec::new();
        if let Some(window) = window {
            let display = window
                .display_handle()
                .map_err(|e| VulkanError::Surface(e.to_string()))?;
            let required = ash_window::enumerate_required_extensions(display.as_raw())
                .map_err(|e| VulkanError::Surface(e.to_string()))?;
            for &name in required {
                // SAFETY: ash-window returns static NUL-terminated names.
                let cname = unsafe { CStr::from_ptr(name) };
                if !has_extension(&available, cname) {
                    return Err(VulkanError::NoSuitableDevice(format!(
                        "no driver supports presenting to windows ({} is missing)",
                        cname.to_string_lossy()
                    )));
                }
            }
            extensions.extend_from_slice(required);
        }

        let validation = match config.validation {
            Validation::Off => false,
            mode => {
                // SAFETY: `entry` is a loaded Vulkan loader.
                let layers = unsafe { entry.enumerate_instance_layer_properties() }
                    .ctx("vkEnumerateInstanceLayerProperties")?;
                let found = layers
                    .iter()
                    .any(|l| l.layer_name_as_c_str().is_ok_and(|n| n == VALIDATION_LAYER))
                    && has_extension(&available, debug_utils::NAME);
                if !found {
                    if mode == Validation::Required {
                        return Err(VulkanError::ValidationUnavailable);
                    }
                    tracing::info!("Vulkan validation layer not installed; continuing without it");
                }
                found
            }
        };

        let log = ValidationLog {
            inner: Arc::new(LogInner {
                enabled: validation,
                errors: Mutex::default(),
            }),
        };

        let mut layers = Vec::new();
        let mut messenger_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                    | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(debug_callback))
            .user_data(Arc::as_ptr(&log.inner).cast_mut().cast());

        let enabled: vk::Bool32 = vk::TRUE;
        let mut sync_setting = vk::LayerSettingEXT::default()
            .layer_name(VALIDATION_LAYER)
            .setting_name(c"validate_sync")
            .ty(vk::LayerSettingTypeEXT::BOOL32);
        sync_setting.value_count = 1;
        sync_setting.p_values = (&raw const enabled).cast();
        let sync_settings = [sync_setting];
        let mut layer_settings = vk::LayerSettingsCreateInfoEXT::default().settings(&sync_settings);
        let legacy_features = [vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION];
        let mut legacy =
            vk::ValidationFeaturesEXT::default().enabled_validation_features(&legacy_features);

        let app_name = CString::new(config.app_name.replace('\0', "")).unwrap_or_default();
        let app_info = vk::ApplicationInfo::default()
            .application_name(&app_name)
            .engine_name(c"Vide")
            .api_version(vk::API_VERSION_1_3);

        let mut use_settings = false;
        let mut use_legacy = false;
        if validation {
            layers.push(VALIDATION_LAYER.as_ptr());
            extensions.push(debug_utils::NAME.as_ptr());
            if config.validation == Validation::Required {
                // SAFETY: `VALIDATION_LAYER` was found in the layer list.
                let layer_exts = unsafe {
                    entry.enumerate_instance_extension_properties(Some(VALIDATION_LAYER))
                }
                .ctx("vkEnumerateInstanceExtensionProperties")?;
                if has_extension(&layer_exts, LAYER_SETTINGS) {
                    extensions.push(LAYER_SETTINGS.as_ptr());
                    use_settings = true;
                } else if has_extension(&layer_exts, VALIDATION_FEATURES) {
                    extensions.push(VALIDATION_FEATURES.as_ptr());
                    use_legacy = true;
                }
            }
        }

        let mut create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_layer_names(&layers)
            .enabled_extension_names(&extensions);
        if validation {
            // Catches errors from instance creation and destruction.
            create_info = create_info.push_next(&mut messenger_info);
        }
        if use_settings {
            create_info = create_info.push_next(&mut layer_settings);
        }
        if use_legacy {
            create_info = create_info.push_next(&mut legacy);
        }

        // SAFETY: Every pointer in `create_info` refers to locals that live
        // through the call, and all named layers and extensions exist.
        let raw = match unsafe { entry.create_instance(&create_info, None) } {
            Err(vk::Result::ERROR_INCOMPATIBLE_DRIVER) => {
                return Err(VulkanError::NoSuitableDevice(
                    "no compatible Vulkan driver is installed".into(),
                ));
            }
            other => other.ctx("vkCreateInstance")?,
        };

        let mut instance = Self {
            surface: window.map(|_| surface::Instance::new(&entry, &raw)),
            entry,
            raw,
            debug: None,
            log,
        };

        if validation {
            let loader = debug_utils::Instance::new(&instance.entry, &instance.raw);
            messenger_info.p_next = std::ptr::null();
            // SAFETY: The debug utils extension is enabled and the log behind
            // `user_data` outlives the messenger.
            let messenger = unsafe { loader.create_debug_utils_messenger(&messenger_info, None) }
                .ctx("vkCreateDebugUtilsMessengerEXT")?;
            instance.debug = Some((loader, messenger));
        }
        Ok(instance)
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: Every child object holds an `Rc<Instance>`, so none remain.
        // `self.log` is dropped after this body, keeping the callback's user
        // data valid through `vkDestroyInstance`.
        unsafe {
            if let Some((loader, messenger)) = &self.debug {
                loader.destroy_debug_utils_messenger(*messenger, None);
            }
            self.raw.destroy_instance(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_validation_errors() {
        let required = std::env::var("VIDE_REQUIRE_GPU").is_ok_and(|v| !v.is_empty() && v != "0");
        let config = RendererConfig {
            validation: Validation::Required,
            ..Default::default()
        };
        let instance = match Instance::new(&config, None) {
            Ok(instance) => instance,
            Err(e) if !required => {
                eprintln!("skipping: {e}");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        let (loader, _) = instance.debug.as_ref().unwrap();
        let data = vk::DebugUtilsMessengerCallbackDataEXT::default().message(c"synthetic");
        // SAFETY: The messenger is alive and `data` is valid.
        unsafe {
            loader.submit_debug_utils_message(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
                vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION,
                &data,
            );
        }
        assert!(
            instance
                .log
                .errors()
                .iter()
                .any(|e| e.contains("synthetic"))
        );
    }
}
