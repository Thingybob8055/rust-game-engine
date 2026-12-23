//! An app without a render app must run as if the plugin were absent.

use bevy::{
    prelude::*,
    render::{
        RenderApp, RenderPlugin,
        settings::{RenderCreation, WgpuSettings},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use engine_render::{EngineRenderPlugin, Material3d, Triangle};

fn run(app: &mut App) {
    app.add_plugins(EngineRenderPlugin);
    app.finish();
    app.cleanup();
    let triangle = app
        .world_mut()
        .spawn((Camera3d::default(), Triangle::default()))
        .id();
    app.world_mut()
        .spawn((Mesh3d::default(), Material3d::default()));
    app.update();
    app.update();
    assert!(app.get_sub_app(RenderApp).is_none());
    assert!(app.world().entity(triangle).contains::<Triangle>());
}

#[test]
fn minimal_plugins() {
    run(App::new().add_plugins(MinimalPlugins));
}

#[test]
fn default_plugins_without_a_graphics_backend() {
    run(App::new().add_plugins(
        DefaultPlugins
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    backends: None,
                    ..default()
                })),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
    ));
}
