//! Shows every engine feature. The same library runs on all six targets.

mod triangle;

use bevy::prelude::*;
use engine_render::EngineRenderPlugin;

#[bevy_main]
pub fn main() {
    app().run();
}

/// The gallery, ready to run. An app shell can add what its platform needs first.
pub fn app() -> App {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Engine gallery".into(),
            canvas: Some("#gallery".into()),
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    .add_plugins((EngineRenderPlugin, triangle::plugin))
    .insert_resource(ClearColor(Color::srgb(0.05, 0.07, 0.12)));
    app
}
