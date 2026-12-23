use super::GpuError;

#[cfg_attr(target_arch = "wasm32", path = "web.rs")]
#[cfg_attr(target_os = "windows", path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
mod native;

const TITLE: &str = "No supported GPU was found";

pub(super) fn show(error: &GpuError) {
    native::show(TITLE, &format!("Details: {error}."));
}
