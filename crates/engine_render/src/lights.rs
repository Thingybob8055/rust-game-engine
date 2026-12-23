use bevy::{
    prelude::*,
    render::{
        Extract,
        render_resource::{ShaderType, UniformBuffer},
        renderer::{RenderDevice, RenderQueue},
    },
};

/// The light in the scene, as `mesh.wesl` reads it.
#[derive(Resource, ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lights {
    /// A unit vector from any surface to the directional light.
    to_light: Vec3,
    /// What a surface that faces the light receives, in lux.
    directional: Vec3,
    /// In candela per square metre.
    ambient: Vec3,
}

pub(crate) fn extract_lights(
    mut lights: ResMut<Lights>,
    directional: Extract<
        Query<(
            Entity,
            &DirectionalLight,
            &GlobalTransform,
            &InheritedVisibility,
        )>,
    >,
    ambient: Extract<Option<Res<GlobalAmbientLight>>>,
) {
    let mut extracted = Lights::default();
    // The order of a query can change, and the choice of light must not.
    if let Some((_, light, transform, _)) = directional
        .iter()
        .filter(|(_, _, _, visibility)| visibility.get())
        .min_by_key(|(entity, ..)| *entity)
    {
        extracted.to_light = transform.back().into();
        extracted.directional = light.color.to_linear().to_vec3() * light.illuminance;
    }
    if let Some(ambient) = ambient.as_ref() {
        extracted.ambient = ambient.color.to_linear().to_vec3() * ambient.brightness;
    }
    lights.set_if_neq(extracted);
}

#[derive(Resource)]
pub(crate) struct LightsBuffer(pub(crate) UniformBuffer<Lights>);

impl Default for LightsBuffer {
    fn default() -> Self {
        let mut buffer = UniformBuffer::default();
        buffer.set_label(Some("lights_uniform"));
        Self(buffer)
    }
}

pub(crate) fn upload_lights(
    lights: Res<Lights>,
    mut buffer: ResMut<LightsBuffer>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    if lights.is_changed() || buffer.0.buffer().is_none() {
        buffer.0.set(*lights);
        buffer.0.write_buffer(&device, &queue);
    }
}
