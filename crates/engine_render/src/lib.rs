//! Our renderer, as a Bevy plugin on `bevy_render` and `bevy_core_pipeline`.
//!
//! Each pass is a system in the schedule of the camera it draws for.

mod triangle;

use bevy::{prelude::*, render::RenderApp};

pub use triangle::Triangle;

/// Adds our passes to every [`Camera3d`].
///
/// Add it after `DefaultPlugins`, because it extends the render app that they create. In an app
/// without a render app, such as a headless server, it does nothing.
#[derive(Debug, Default)]
pub struct EngineRenderPlugin;

impl Plugin for EngineRenderPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_none() {
            info!("No render app, so EngineRenderPlugin draws nothing");
            return;
        }
        app.add_plugins(triangle::TrianglePlugin);
    }
}
