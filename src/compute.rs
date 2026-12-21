//! Cross-platform GPU inventory using wgpu's native backends.
//! This reports detected adapters only; it does not claim that a model can
//! execute on a device or expose vendor VRAM values that wgpu cannot query.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputeDevice {
    pub id: String,
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub device_type: String,
    pub backend: String,
    pub driver: String,
    pub driver_info: String,
    pub max_buffer_size_bytes: u64,
    pub dedicated_vram_bytes: Option<u64>,
    pub execution_status: String,
}

pub fn enumerate_gpus() -> Vec<ComputeDevice> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
    let mut devices = Vec::new();

    for adapter in instance.enumerate_adapters(wgpu::Backends::all()) {
        let info = adapter.get_info();
        let limits = adapter.limits();
        let device_type = match info.device_type {
            wgpu::DeviceType::IntegratedGpu => "integrated",
            wgpu::DeviceType::DiscreteGpu => "discrete",
            wgpu::DeviceType::VirtualGpu => "virtual",
            wgpu::DeviceType::Cpu => "cpu",
            wgpu::DeviceType::Other => "other",
        };
        let backend = format!("{:?}", info.backend).to_lowercase();
        let id = format!("{}:{}:{}:{}", backend, info.vendor, info.device, info.name);
        devices.push(ComputeDevice {
            id,
            name: info.name,
            vendor_id: info.vendor,
            device_id: info.device,
            device_type: device_type.into(),
            backend,
            driver: info.driver,
            driver_info: info.driver_info,
            max_buffer_size_bytes: limits.max_buffer_size,
            // wgpu deliberately does not expose a portable VRAM budget API.
            dedicated_vram_bytes: None,
            execution_status: "detected_only".into(),
        });
    }

    devices
}
