//! A Vulkan pipeline cache persisted between runs.

use std::fs;
use std::path::{Path, PathBuf};

use ash::vk;

use crate::device::Gpu;
use crate::{VkContext, VulkanError};

const MAGIC: &[u8; 8] = b"VIDEPC01";
/// Magic, driver version, payload length and checksum.
const HEADER: usize = 8 + 4 + 8 + 8;
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// Identifies the device and driver a cache was produced by.
#[derive(Clone, Copy)]
struct Identity {
    vendor: u32,
    device: u32,
    driver: u32,
    uuid: [u8; 16],
}

pub(crate) struct PipelineCache {
    pub handle: vk::PipelineCache,
    path: Option<PathBuf>,
    identity: Identity,
    saved: u64,
}

fn checksum(bytes: &[u8]) -> u64 {
    // FNV-1a, enough to catch truncation and accidental corruption.
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn encode(identity: Identity, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + payload.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&identity.driver.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(&checksum(payload).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Returns the payload if the file is intact and belongs to this driver.
///
/// Drivers are meant to validate cache data themselves, but some do not, so
/// the Vulkan header is checked here too.
fn decode(identity: Identity, file: &[u8]) -> Option<&[u8]> {
    let u32_at = |b: &[u8], i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let u64_at = |b: &[u8], i: usize| Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?));
    if file.get(..8)? != MAGIC || u32_at(file, 8)? != identity.driver {
        return None;
    }
    let payload = file.get(HEADER..)?;
    if u64_at(file, 12)? != payload.len() as u64 || u64_at(file, 20)? != checksum(payload) {
        return None;
    }
    let header_len = u32_at(payload, 0)?;
    let valid = header_len >= 32
        && header_len as usize <= payload.len()
        && u32_at(payload, 4)? == vk::PipelineCacheHeaderVersion::ONE.as_raw() as u32
        && u32_at(payload, 8)? == identity.vendor
        && u32_at(payload, 12)? == identity.device
        && payload.get(16..32)? == identity.uuid;
    valid.then_some(payload)
}

fn load(path: &Path) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > MAX_FILE {
        return None;
    }
    fs::read(path).ok()
}

fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // Write beside the target and rename, so readers never see half a file.
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = fs::write(&temp, bytes).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

impl PipelineCache {
    pub fn new(gpu: &Gpu, dir: Option<&Path>) -> Result<Self, VulkanError> {
        let props = &gpu.properties;
        let identity = Identity {
            vendor: props.vendor_id,
            device: props.device_id,
            driver: props.driver_version,
            uuid: props.pipeline_cache_uuid,
        };
        let path = dir.map(|d| {
            d.join(format!(
                "pipelines-{:04x}-{:04x}.bin",
                identity.vendor, identity.device
            ))
        });
        let file = path.as_deref().and_then(load).unwrap_or_default();
        let initial = decode(identity, &file).unwrap_or_default();
        if !file.is_empty() && initial.is_empty() {
            tracing::info!("ignoring a stale or damaged pipeline cache");
        }
        let create = |data: &[u8]| {
            let info = vk::PipelineCacheCreateInfo::default().initial_data(data);
            // SAFETY: The device is alive and `data` is empty or was produced
            // by this same driver and passed the header and checksum checks.
            unsafe { gpu.raw.create_pipeline_cache(&info, None) }
        };
        let (handle, saved) = match create(initial) {
            Ok(handle) => (handle, checksum(initial)),
            Err(_) if !initial.is_empty() => {
                (create(&[]).ctx("vkCreatePipelineCache")?, checksum(&[]))
            }
            Err(e) => return Err(e).ctx("vkCreatePipelineCache"),
        };
        Ok(Self {
            handle,
            path,
            identity,
            saved,
        })
    }

    /// Writes the cache to disk if it changed. Failures are only logged.
    pub fn save(&mut self, gpu: &Gpu) {
        let Some(path) = &self.path else { return };
        // SAFETY: The cache belongs to this device.
        let data = match unsafe { gpu.raw.get_pipeline_cache_data(self.handle) } {
            Ok(data) => data,
            Err(e) => {
                tracing::warn!("could not read the pipeline cache: {e}");
                return;
            }
        };
        let sum = checksum(&data);
        if data.is_empty() || sum == self.saved {
            return;
        }
        match store(path, &encode(self.identity, &data)) {
            Ok(()) => self.saved = sum,
            Err(e) => tracing::warn!("could not save the pipeline cache: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Identity = Identity {
        vendor: 1,
        device: 2,
        driver: 3,
        uuid: [7; 16],
    };

    fn payload() -> Vec<u8> {
        let mut p = Vec::new();
        for v in [32u32, 1, 1, 2] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        p.extend_from_slice(&[7; 16]);
        p.extend_from_slice(b"driver data");
        p
    }

    #[test]
    fn round_trips() {
        let p = payload();
        assert_eq!(decode(ID, &encode(ID, &p)), Some(p.as_slice()));
    }

    #[test]
    fn rejects_foreign_or_damaged_data() {
        let file = encode(ID, &payload());
        assert!(decode(Identity { driver: 9, ..ID }, &file).is_none());
        assert!(decode(Identity { device: 9, ..ID }, &file).is_none());
        assert!(
            decode(
                Identity {
                    uuid: [0; 16],
                    ..ID
                },
                &file
            )
            .is_none()
        );
        assert!(decode(ID, &file[..file.len() - 1]).is_none());
        assert!(decode(ID, &[]).is_none());
        assert!(decode(ID, &encode(ID, b"short")).is_none());
        let mut damaged = file;
        *damaged.last_mut().unwrap() ^= 1;
        assert!(decode(ID, &damaged).is_none());
    }
}
