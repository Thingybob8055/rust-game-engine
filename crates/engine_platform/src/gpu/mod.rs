//! Finds out whether the GPU is good enough before Bevy starts its renderer, which panics
//! when it is not.

mod check;
mod message;

pub use check::{Gpu, GpuError};

use bevy::app::AppExit;

/// Checks the GPU and passes the result to `then`.
///
/// On native targets this returns what `then` returns. A browser answers later, and its only
/// thread must not wait, so there this returns [`AppExit::Success`] at once and `then` runs
/// when the answer arrives.
pub fn with_gpu(then: impl FnOnce(Result<Gpu, GpuError>) -> AppExit + 'static) -> AppExit {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async {
            then(check::check().await);
        });
        AppExit::Success
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let result = bevy::tasks::futures::now_or_never(check::check())
            .expect("wgpu's native futures are ready the first time they are polled");
        then(result)
    }
}

/// Tells the player that no GPU can run this app, without using a GPU.
///
/// On desktop and Android this returns when the player closes the message. In a browser it
/// returns at once and the message stays on the page. On iOS it does not return, because an
/// iOS app may not close itself.
pub fn show_no_gpu_message(error: &GpuError) {
    message::show(error);
}
