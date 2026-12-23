use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};

const ADVICE: &str = "This app needs a graphics card that supports DirectX 12 or Vulkan 1.1.\n\n\
    Installing the latest graphics driver from NVIDIA, AMD or Intel often fixes this.";

pub(super) fn show(title: &str, details: &str) {
    let text = wide(&format!("{ADVICE}\n\n{details}"));
    let title = wide(title);
    // SAFETY: both strings end in a zero and live until the call returns, and a message box
    // may have no owner window.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
