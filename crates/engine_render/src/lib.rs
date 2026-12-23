//! Our renderer, as a Bevy plugin on `bevy_render` and `bevy_core_pipeline`.
//!
//! Each pass is a system in the schedule of the camera it draws for.

mod gltf;
mod instances;
mod lights;
mod material;
mod mesh_pass;
mod triangle;

use bevy::{prelude::*, render::RenderApp};

pub use material::{Material, Material3d};
pub use triangle::Triangle;

/// Adds our passes to every [`Camera3d`]: entities with a [`Mesh3d`] and a [`Material3d`], lit by
/// one [`DirectionalLight`] and the [`GlobalAmbientLight`], and the [`Triangle`].
///
/// glTF scenes that load after this plugin is added get a [`Material3d`] on each mesh.
///
/// Add it after `DefaultPlugins`, because it extends the render app that they create. In an app
/// without a render app, such as a headless server, it draws nothing.
#[derive(Debug, Default)]
pub struct EngineRenderPlugin;

impl Plugin for EngineRenderPlugin {
    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<AssetServer>() {
            app.init_asset::<Material>()
                .register_type::<Material>()
                .register_type::<Material3d>();
            gltf::add_material_handler(app);
        }

        if app.get_sub_app(RenderApp).is_none() {
            info!("No render app, so EngineRenderPlugin draws nothing");
            return;
        }
        app.add_plugins((mesh_pass::MeshPassPlugin, triangle::TrianglePlugin));
    }
}

/// What the mesh pass did in the last frame. A resource in the [`RenderApp`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshStats {
    /// Mesh instances sent to the GPU. Zero when nothing was spawned and nothing moved.
    pub instances_uploaded: usize,
    /// Draw calls, over all cameras.
    pub draws: usize,
}
