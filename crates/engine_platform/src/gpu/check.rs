use bevy::image::CompressedImageFormats;
use bevy::render::renderer::{
    RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue,
};
use bevy::render::settings::{RenderCreation, WgpuSettings, WgpuSettingsPriority};
use thiserror::Error;
use wgpu::{Adapter, Backend, Backends, DeviceType, Instance, Limits};

/// A GPU that meets the engine's minimum, with its device already open.
pub struct Gpu {
    instance: Instance,
    adapter: Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Gpu {
    pub fn info(&self) -> RenderAdapterInfo {
        RenderAdapterInfo::new(self.adapter.get_info())
    }

    /// Whether the processor stands in for a GPU, which is very slow.
    pub fn is_software(&self) -> bool {
        self.adapter.get_info().device_type == DeviceType::Cpu
    }

    /// The compressed texture formats this GPU can sample, such as BC and ASTC.
    pub fn texture_formats(&self) -> CompressedImageFormats {
        CompressedImageFormats::from_features(self.device.features())
    }

    /// Hands the open device to Bevy's `RenderPlugin`, so that Bevy does not open a second one.
    pub fn into_render_creation(self) -> RenderCreation {
        let info = self.info();
        RenderCreation::manual(
            RenderDevice::from(self.device),
            RenderQueue::new(self.queue),
            info,
            RenderAdapter::new(self.adapter),
            RenderInstance::new(self.instance),
        )
    }
}

/// Why no GPU can run the engine. The text is shown to players, so it avoids wgpu's terms.
#[derive(Debug, Error)]
pub enum GpuError {
    #[error("this browser does not offer WebGPU, or it is turned off")]
    NoWebGpu,
    #[error("browsers offer WebGPU only on https pages, and this page is not one")]
    InsecurePage,
    #[error("no GPU or graphics driver was found")]
    NoAdapter(#[source] wgpu::RequestAdapterError),
    #[error("{gpu} can only be used through {backend}")]
    UnsupportedBackend { gpu: String, backend: Backend },
    #[error("{gpu} supports Vulkan {major}.{minor}, and 1.1 is needed")]
    VulkanTooOld { gpu: String, major: u32, minor: u32 },
    #[error("{gpu} is below the minimum: {missing}")]
    BelowLimits { gpu: String, missing: String },
    #[error("{gpu} was found but could not be started")]
    NoDevice {
        gpu: String,
        #[source]
        source: wgpu::RequestDeviceError,
    },
    #[error("the check was made to fail by the force-no-gpu feature")]
    Forced,
}

pub(super) async fn check() -> Result<Gpu, GpuError> {
    if cfg!(feature = "force-no-gpu") {
        return Err(GpuError::Forced);
    }
    check_page()?;

    let settings = WgpuSettings::default();
    let instance = open_instance(&settings);
    let adapter = find_adapter(&instance, &settings)
        .await
        .map_err(GpuError::NoAdapter)?;
    check_adapter(&adapter)?;
    let (device, queue) =
        open_device(&adapter, &settings)
            .await
            .map_err(|source| GpuError::NoDevice {
                gpu: gpu_name(&adapter),
                source,
            })?;

    Ok(Gpu {
        instance,
        adapter,
        device,
        queue,
    })
}

fn check_adapter(adapter: &Adapter) -> Result<(), GpuError> {
    let gpu = gpu_name(adapter);
    let backend = adapter.get_info().backend;

    match backend {
        Backend::Metal | Backend::Dx12 | Backend::BrowserWebGpu => {}
        Backend::Vulkan => {
            if let Some((major, minor)) = vulkan_version(adapter)
                && (major, minor) < (1, 1)
            {
                return Err(GpuError::VulkanTooOld { gpu, major, minor });
            }
        }
        Backend::Gl | Backend::Noop => {
            return Err(GpuError::UnsupportedBackend { gpu, backend });
        }
    }

    let missing = missing_limits(&adapter.limits());
    if missing.is_empty() {
        Ok(())
    } else {
        Err(GpuError::BelowLimits { gpu, missing })
    }
}

/// Browsers may hide the GPU's name to protect the player's privacy.
fn gpu_name(adapter: &Adapter) -> String {
    let name = adapter.get_info().name;
    if name.is_empty() {
        "the GPU".into()
    } else {
        name
    }
}

/// Lists each of WebGPU's default limits that `available` does not reach.
fn missing_limits(available: &Limits) -> String {
    let mut missing = Vec::new();
    Limits::defaults().check_limits_with_fail_fn(available, false, |name, needed, found| {
        missing.push(format!("{name} is {found}, needs {needed}"));
    });
    missing.join("; ")
}

// The three functions below choose the same GPU, features and limits as
// `bevy_render::renderer::initialize_renderer` in Bevy 0.20.1, which cannot be called instead
// because it panics on failure. Compare them again on every Bevy upgrade.

fn open_instance(settings: &WgpuSettings) -> Instance {
    Instance::new(wgpu::InstanceDescriptor {
        backends: settings.backends.unwrap_or(Backends::empty()),
        flags: settings.instance_flags,
        memory_budget_thresholds: settings.instance_memory_budget_thresholds,
        display: None,
        backend_options: wgpu::BackendOptions {
            gl: wgpu::GlBackendOptions {
                gles_minor_version: settings.gles3_minor_version,
                ..Default::default()
            },
            dx12: wgpu::Dx12BackendOptions {
                shader_compiler: settings.dx12_shader_compiler.clone(),
                presentation_system: wgpu::wgt::Dx12SwapchainKind::from_env().unwrap_or_default(),
                latency_waitable_object: wgpu::wgt::Dx12UseFrameLatencyWaitableObject::from_env()
                    .unwrap_or_default(),
                ..Default::default()
            },
            ..Default::default()
        },
    })
}

async fn find_adapter(
    instance: &Instance,
    settings: &WgpuSettings,
) -> Result<Adapter, wgpu::RequestAdapterError> {
    if let Ok(name) = std::env::var("WGPU_ADAPTER_NAME") {
        let name = name.to_lowercase();
        let adapters = instance
            .enumerate_adapters(settings.backends.unwrap_or(Backends::empty()))
            .await;
        let named = adapters
            .into_iter()
            .find(|adapter| adapter.get_info().name.to_lowercase().contains(&name));
        if let Some(adapter) = named {
            return Ok(adapter);
        }
    }

    let force_fallback_adapter = std::env::var("WGPU_FORCE_FALLBACK_ADAPTER")
        .map_or(settings.force_fallback_adapter, |value| {
            !matches!(value.as_str(), "" | "0" | "false")
        });
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: settings.power_preference,
            // Bevy has no window yet at this point either.
            compatible_surface: None,
            force_fallback_adapter,
            apply_limit_buckets: false,
        })
        .await
}

async fn open_device(
    adapter: &Adapter,
    settings: &WgpuSettings,
) -> Result<(wgpu::Device, wgpu::Queue), wgpu::RequestDeviceError> {
    let mut features = wgpu::Features::empty();
    let mut limits = settings.limits.clone();
    if matches!(settings.priority, WgpuSettingsPriority::Functionality) {
        features = adapter.features();
        if adapter.get_info().device_type == DeviceType::DiscreteGpu {
            // Reading such buffers crosses the PCI-E bus on every access.
            features.remove(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS);
        }
        limits = adapter.limits();
    }

    adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: settings.device_label.as_deref(),
            required_features: features | settings.features,
            required_limits: limits,
            // SAFETY: Bevy opts in the same way. This only allows opening a device that lists
            // experimental features; the engine uses none of them.
            experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
            memory_hints: settings.memory_hints.clone(),
            trace: wgpu::Trace::Off,
        })
        .await
}

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
fn vulkan_version(adapter: &Adapter) -> Option<(u32, u32)> {
    // SAFETY: the adapter is only read, and nothing taken from it outlives this function.
    let adapter = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let version = adapter
        .physical_device_capabilities()
        .properties()
        .api_version;
    Some(((version >> 22) & 0x7f, (version >> 12) & 0x3ff))
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
fn vulkan_version(_: &Adapter) -> Option<(u32, u32)> {
    None
}

/// Tells apart the two cases where a browser hides WebGPU, because the player can fix each one
/// in a different way.
#[cfg(target_arch = "wasm32")]
fn check_page() -> Result<(), GpuError> {
    let Some(window) = web_sys::window() else {
        return Ok(());
    };
    if web_sys::js_sys::Reflect::has(&window.navigator(), &"gpu".into()).unwrap_or(false) {
        Ok(())
    } else if window.is_secure_context() {
        Err(GpuError::NoWebGpu)
    } else {
        Err(GpuError::InsecurePage)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn check_page() -> Result<(), GpuError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webgpu_defaults_are_enough() {
        assert_eq!(missing_limits(&Limits::defaults()), "");
    }

    #[test]
    fn every_limit_that_is_too_low_is_named() {
        let available = Limits {
            max_texture_dimension_2d: 4096,
            min_uniform_buffer_offset_alignment: 512,
            ..Limits::defaults()
        };
        assert_eq!(
            missing_limits(&available),
            "max_texture_dimension_2d is 4096, needs 8192; \
             min_uniform_buffer_offset_alignment is 512, needs 256"
        );
    }
}
