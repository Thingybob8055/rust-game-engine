//! A still, textured glTF scene with one light, and Bevy UI text on top.

use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(1.3, 2.2, 4.2).looking_at(Vec3::new(0.0, 0.45, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            // Full daylight is too bright for this camera without tone mapping.
            illuminance: 2_500.0,
            ..default()
        },
        Transform::from_xyz(2.0, 5.0, 3.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn(WorldAssetRoot(
        asset_server.load(GltfAssetLabel::Scene(0).from_asset("scene/scene.gltf")),
    ));
    commands.spawn((
        Text::new("Bevy UI text, over a glTF scene"),
        Node {
            position_type: PositionType::Absolute,
            bottom: percent(12),
            width: percent(100),
            ..default()
        },
        TextLayout::justify(Justify::Center),
    ));
}
