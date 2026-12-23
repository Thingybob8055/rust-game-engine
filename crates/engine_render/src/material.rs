use bevy::{
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    math::Vec4,
    prelude::*,
    render::{
        render_asset::{PrepareAssetError, RenderAsset},
        render_resource::{Buffer, BufferInitDescriptor, BufferUsages, ShaderType, encase},
        renderer::RenderDevice,
    },
};

/// How the surface of a mesh looks.
///
/// Materials are always opaque for now.
#[derive(Asset, Reflect, Clone, Debug, PartialEq)]
#[reflect(Default, Debug, Clone, PartialEq)]
pub struct Material {
    /// Multiplied with the texture.
    pub base_color: Color,
    /// Read with the mesh's first set of texture coordinates. If the image fails to load, the mesh
    /// is drawn with a magenta and black checkerboard instead.
    #[dependency]
    pub base_color_texture: Option<Handle<Image>>,
    /// Draws the back of every triangle too, lit from its own side.
    pub double_sided: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: Color::WHITE,
            base_color_texture: None,
            double_sided: false,
        }
    }
}

/// Draws the entity's [`Mesh3d`] with a [`Material`].
#[derive(Component, Reflect, Clone, Debug, Default, Deref, DerefMut, PartialEq, Eq)]
#[reflect(Component, Default, Debug, Clone, PartialEq)]
pub struct Material3d(pub Handle<Material>);

#[derive(ShaderType)]
pub(crate) struct MaterialUniform {
    base_color: Vec4,
}

pub(crate) struct GpuMaterial {
    pub(crate) uniform: Buffer,
    pub(crate) base_color_texture: Option<AssetId<Image>>,
    pub(crate) double_sided: bool,
}

impl RenderAsset for GpuMaterial {
    type SourceAsset = Material;
    type Param = SRes<RenderDevice>;

    fn prepare_asset(
        material: Material,
        _: AssetId<Material>,
        render_device: &mut SystemParamItem<Self::Param>,
        _: Option<&Self>,
    ) -> Result<Self, PrepareAssetError<Material>> {
        Ok(Self {
            uniform: create_material_uniform(render_device, material.base_color),
            base_color_texture: material.base_color_texture.as_ref().map(Handle::id),
            double_sided: material.double_sided,
        })
    }
}

pub(crate) fn create_material_uniform(render_device: &RenderDevice, base_color: Color) -> Buffer {
    let uniform = MaterialUniform {
        base_color: base_color.to_linear().to_vec4(),
    };
    let mut bytes = encase::UniformBuffer::new(Vec::new());
    // Writing to a `Vec` cannot run out of space.
    let _ = bytes.write(&uniform);
    render_device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("material_uniform"),
        contents: bytes.as_ref(),
        usage: BufferUsages::UNIFORM,
    })
}
