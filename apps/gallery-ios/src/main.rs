//! Starts the gallery on iPhone and iPad.

use bevy::{
    prelude::*,
    window::{MonitorSelection, PrimaryWindow, WindowMode},
};
use bevy_ios_app_delegate::IosAppDelegatePlugin;

fn main() {
    let mut app = gallery::app();
    app.add_plugins(IosAppDelegatePlugin);

    // For a windowed app, winit creates a window of the requested desktop size, which does not
    // match any phone. Full screen makes it use the size of the screen.
    let world = app.world_mut();
    for mut window in world
        .query_filtered::<&mut Window, With<PrimaryWindow>>()
        .iter_mut(world)
    {
        window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Primary);
    }

    app.run();
}
