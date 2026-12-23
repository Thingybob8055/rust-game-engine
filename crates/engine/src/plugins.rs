use bevy::DefaultPlugins;
use bevy::app::{App, Plugin, PluginGroup, PluginGroupBuilder};
use bevy::image::CompressedImageFormats;
use bevy::log::{LogPlugin, info, warn};
use bevy::render::RenderPlugin;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::utils::default;
use engine_platform::gpu::Gpu;

/// Bevy's [`DefaultPlugins`], drawing with the GPU that [`start`](crate::start) checked.
///
/// Change a plugin's settings with [`PluginGroup::set`], as for `DefaultPlugins`.
pub struct EnginePlugins {
    gpu: Gpu,
}

impl EnginePlugins {
    pub(crate) fn new(gpu: Gpu) -> Self {
        Self { gpu }
    }

    /// The compressed texture formats this GPU can sample, such as BC and ASTC.
    pub fn texture_formats(&self) -> CompressedImageFormats {
        self.gpu.texture_formats()
    }
}

impl PluginGroup for EnginePlugins {
    fn build(self) -> PluginGroupBuilder {
        let log_gpu = LogGpu {
            info: self.gpu.info(),
            is_software: self.gpu.is_software(),
            texture_formats: self.gpu.texture_formats(),
        };
        PluginGroupBuilder::start::<Self>()
            .add_group(DefaultPlugins)
            .add_after::<LogPlugin>(log_gpu)
            .set(RenderPlugin {
                render_creation: self.gpu.into_render_creation(),
                ..default()
            })
    }
}

/// Bevy logs the GPU only when it picks one itself.
struct LogGpu {
    info: RenderAdapterInfo,
    is_software: bool,
    texture_formats: CompressedImageFormats,
}

impl Plugin for LogGpu {
    fn build(&self, _: &mut App) {
        info!("{:?}", *self.info);
        info!("Compressed textures: {:?}", self.texture_formats);
        if self.is_software {
            warn!("This GPU is emulated in software, so expect a very low frame rate.");
        }
    }
}
