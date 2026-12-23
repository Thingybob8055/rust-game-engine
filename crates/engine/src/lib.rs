//! The one crate a game depends on: Bevy, set up for this engine.
//!
//! ```no_run
//! use bevy::prelude::*;
//!
//! fn main() -> AppExit {
//!     engine::start(|engine_plugins| App::new().add_plugins(engine_plugins).run())
//! }
//! ```

mod plugins;

pub use bevy;
pub use plugins::EnginePlugins;

use std::error::Error;

use bevy::app::{App, AppExit};
use bevy::log::{LogPlugin, error};
use engine_platform::gpu::{show_no_gpu_message, with_gpu};

/// Checks the GPU, then calls `game` with the plugins to add to its [`App`].
///
/// If no GPU can run the engine, `game` is not called. The player sees a message instead, and
/// this returns an error for `main` to return.
///
/// In a browser this returns [`AppExit::Success`] before `game` is called, because the browser
/// answers later. Do nothing after it.
pub fn start(game: impl FnOnce(EnginePlugins) -> AppExit + 'static) -> AppExit {
    with_gpu(|result| match result {
        Ok(gpu) => game(EnginePlugins::new(gpu)),
        Err(error) => {
            // The game's own logger starts with its app, which does not exist yet.
            App::new().add_plugins(LogPlugin::default());
            match error.source() {
                Some(source) => error!("No supported GPU was found: {error} ({source})"),
                None => error!("No supported GPU was found: {error}"),
            }
            show_no_gpu_message(&error);
            AppExit::error()
        }
    })
}
