//! Shows every engine feature. The same library runs on all six targets.

mod pages;

use bevy::{asset::AssetMetaCheck, prelude::*};
use engine_render::EngineRenderPlugin;

/// Opens the page named by the first command-line argument.
#[bevy_main]
pub fn main() {
    // Empty in a browser and on Android, which have no command line.
    run(std::env::args().nth(1));
}

/// Opens the page called `page`, or the first page if there is no such page.
pub fn run(page: Option<String>) {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Engine gallery".into(),
                    canvas: Some("#gallery".into()),
                    fit_canvas_to_parent: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                // No asset here has a meta file, and `trunk serve` answers a request for a file
                // that does not exist with the page itself.
                meta_check: AssetMetaCheck::Never,
                ..default()
            }),
    )
    .add_plugins(EngineRenderPlugin)
    .insert_resource(ClearColor(Color::srgb(0.05, 0.07, 0.12)));
    pages::add_page(&mut app, page.as_deref());
    app.run();
}
