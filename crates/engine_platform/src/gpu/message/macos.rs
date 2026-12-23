use bevy::log::error;
use objc2_app_kit::{NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::{MainThreadMarker, NSString};

const ADVICE: &str = "This app needs a Mac with a GPU that supports Metal. \
    Updating macOS often fixes this.";

pub(super) fn show(title: &str, details: &str) {
    let Some(main_thread) = MainThreadMarker::new() else {
        error!("Could not show the message, because this is not the main thread");
        return;
    };

    let app = NSApplication::sharedApplication(main_thread);
    // Without these two, an app started from a terminal opens the alert behind other windows.
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    #[expect(
        deprecated,
        reason = "its replacement needs macOS 14, and does not take focus"
    )]
    app.activateIgnoringOtherApps(true);

    // SAFETY: this is the main thread, and an alert may run before the app's own event loop.
    unsafe {
        let alert = NSAlert::new(main_thread);
        alert.setAlertStyle(NSAlertStyle::Critical);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(&format!("{ADVICE}\n\n{details}")));
        alert.runModal();
    }
}
