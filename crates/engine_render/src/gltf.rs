use bevy::{
    asset::LoadContext,
    gltf::{
        GltfAssetLabel, GltfLoaderSettings, GltfMaterial,
        extensions::{ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers},
        gltf,
    },
    prelude::*,
};

use crate::{Material, Material3d};

/// Makes every glTF scene that loads from now on use our materials.
pub(crate) fn add_material_handler(app: &mut App) {
    let Some(handlers) = app.world().get_resource::<GltfExtensionHandlers>() else {
        return;
    };
    match handlers.0.try_write() {
        Some(mut handlers) => handlers.push(Box::new(MaterialHandler)),
        None => error!("glTF scenes will have no materials: a glTF file is already loading"),
    }
}

#[derive(Clone)]
struct MaterialHandler;

impl GltfExtensionHandler for MaterialHandler {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_root(
        &mut self,
        load_context: &mut LoadContext<'_>,
        _: &gltf::Gltf,
        _: &GltfLoaderSettings,
    ) {
        load_context.add_labeled_asset(
            label(&GltfAssetLabel::DefaultMaterial.to_string()),
            Material::from(&GltfMaterial::default()),
        );
    }

    fn on_material(
        &mut self,
        load_context: &mut LoadContext<'_>,
        _: &gltf::Material,
        _: Handle<GltfMaterial>,
        material: &GltfMaterial,
        material_label: &str,
    ) {
        load_context.add_labeled_asset(label(material_label), Material::from(material));
    }

    fn on_spawn_mesh_and_material(
        &mut self,
        load_context: &mut LoadContext<'_>,
        _: &gltf::Primitive,
        _: &gltf::Mesh,
        _: &gltf::Material,
        entity: &mut EntityWorldMut,
        material_label: &str,
    ) {
        entity.insert(Material3d(
            load_context.get_label_handle(label(material_label)),
        ));
    }
}

/// The name of our material beside Bevy's `GltfMaterial` in the same file.
fn label(material_label: &str) -> String {
    format!("{material_label}/engine")
}

impl From<&GltfMaterial> for Material {
    fn from(material: &GltfMaterial) -> Self {
        Self {
            base_color: material.base_color,
            base_color_texture: material.base_color_texture.clone(),
            double_sided: material.double_sided,
        }
    }
}
