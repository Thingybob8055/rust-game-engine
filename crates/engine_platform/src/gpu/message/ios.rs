use std::cell::OnceCell;
use std::ffi::{c_char, c_int};
use std::ptr::NonNull;

use bevy::log::error;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::AnyObject;
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability};
use objc2_foundation::{
    MainThreadMarker, NSBundle, NSDictionary, NSObject, NSObjectProtocol, NSString, ns_string,
};
use objc2_ui_kit::{
    NSTextAlignment, UIApplication, UIApplicationDelegate, UIApplicationLaunchOptionsKey,
    UIApplicationMain, UIColor, UILabel, UIResponder, UIScene, UISceneConfiguration,
    UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIViewAutoresizing,
    UIViewController, UIWindow, UIWindowScene, UIWindowSceneDelegate,
};

const ADVICE: &str = "This device's GPU does not support what this app needs. \
    Updating to the latest version of iOS may fix this.";

const MARGIN: f64 = 32.0;

unsafe extern "C" {
    fn _NSGetArgc() -> *mut c_int;
    fn _NSGetArgv() -> *mut *mut *mut c_char;
}

thread_local! {
    // UIKit creates the delegates itself, so the text cannot be passed to them.
    static TEXT: OnceCell<String> = const { OnceCell::new() };
}

pub(super) fn show(title: &str, details: &str) {
    if MainThreadMarker::new().is_none() {
        error!("Could not show the message, because this is not the main thread");
        return;
    }
    TEXT.with(|text| {
        text.get_or_init(|| format!("{title}\n\n{ADVICE}\n\n{details}"));
    });

    let delegate = NSString::from_str(AppDelegate::class().name());
    // SAFETY: this is the main thread, the arguments are the process's own, and nothing has
    // started UIKit before, because Bevy only does so when the game runs.
    unsafe {
        UIApplicationMain(
            *_NSGetArgc(),
            NonNull::new(*_NSGetArgv()).expect("a process always has an argument list"),
            None,
            Some(&delegate),
        );
    }
}

declare_class!(
    struct AppDelegate;

    // SAFETY: `UIResponder` may be subclassed, UIKit uses app delegates on the main thread only,
    // and this type does not implement `Drop`.
    unsafe impl ClassType for AppDelegate {
        #[inherits(NSObject)]
        type Super = UIResponder;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "EngineNoGpuAppDelegate";
    }

    impl DeclaredClass for AppDelegate {
        type Ivars = OnceCell<Retained<UIWindow>>;
    }

    unsafe impl AppDelegate {
        #[method_id(init)]
        fn init(this: Allocated<Self>) -> Option<Retained<Self>> {
            let this = this.set_ivars(OnceCell::new());
            // SAFETY: `init` is the designated initializer of `UIResponder`.
            unsafe { msg_send_id![super(this), init] }
        }
    }

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl UIApplicationDelegate for AppDelegate {
        #[method(application:didFinishLaunchingWithOptions:)]
        fn did_finish_launching(
            &self,
            _app: &UIApplication,
            _options: Option<&NSDictionary<UIApplicationLaunchOptionsKey, AnyObject>>,
        ) -> bool {
            if !uses_scenes() {
                let main_thread = MainThreadMarker::from(self);
                // SAFETY: UIKit calls this on the main thread, after it is ready for windows.
                // A window made without a frame fills the screen.
                let window = unsafe { UIWindow::new(main_thread) };
                show_text(self.ivars().get_or_init(|| window), main_thread);
            }
            true
        }

        #[method_id(application:configurationForConnectingSceneSession:options:)]
        fn scene_configuration(
            &self,
            _app: &UIApplication,
            session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) -> Retained<UISceneConfiguration> {
            // SAFETY: UIKit calls this on the main thread, and `SceneDelegate` implements the
            // protocol that a scene's delegate class needs.
            unsafe {
                let configuration = UISceneConfiguration::configurationWithName_sessionRole(
                    None,
                    &session.role(),
                    MainThreadMarker::from(self),
                );
                configuration.setDelegateClass(Some(SceneDelegate::class()));
                configuration
            }
        }
    }
);

declare_class!(
    struct SceneDelegate;

    // SAFETY: as for `AppDelegate`.
    unsafe impl ClassType for SceneDelegate {
        #[inherits(NSObject)]
        type Super = UIResponder;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "EngineNoGpuSceneDelegate";
    }

    impl DeclaredClass for SceneDelegate {
        type Ivars = OnceCell<Retained<UIWindow>>;
    }

    unsafe impl SceneDelegate {
        #[method_id(init)]
        fn init(this: Allocated<Self>) -> Option<Retained<Self>> {
            let this = this.set_ivars(OnceCell::new());
            // SAFETY: `init` is the designated initializer of `UIResponder`.
            unsafe { msg_send_id![super(this), init] }
        }
    }

    unsafe impl NSObjectProtocol for SceneDelegate {}

    unsafe impl UISceneDelegate for SceneDelegate {
        #[method(scene:willConnectToSession:options:)]
        fn will_connect(
            &self,
            scene: &UIScene,
            _session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) {
            if !scene.isKindOfClass(UIWindowScene::class()) {
                return;
            }
            // SAFETY: the class was checked above.
            let scene = unsafe { &*std::ptr::from_ref(scene).cast::<UIWindowScene>() };
            let main_thread = MainThreadMarker::from(self);
            // SAFETY: UIKit calls this on the main thread, with a scene that is connecting.
            let window = unsafe { UIWindow::initWithWindowScene(main_thread.alloc(), scene) };
            show_text(self.ivars().get_or_init(|| window), main_thread);
        }
    }

    unsafe impl UIWindowSceneDelegate for SceneDelegate {}
);

/// Apps built with the iOS 27 SDK must use scenes; without this entry UIKit connects none.
fn uses_scenes() -> bool {
    // SAFETY: reading the app's own `Info.plist` has no preconditions.
    unsafe {
        NSBundle::mainBundle()
            .objectForInfoDictionaryKey(ns_string!("UIApplicationSceneManifest"))
            .is_some()
    }
}

fn show_text(window: &UIWindow, main_thread: MainThreadMarker) {
    // SAFETY: `main_thread` proves the thread, and every object is owned by the window.
    unsafe {
        let controller = UIViewController::new(main_thread);
        if let Some(view) = controller.view() {
            view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
            let mut frame = view.bounds();
            frame.origin.x += MARGIN;
            frame.origin.y += MARGIN;
            frame.size.width -= 2.0 * MARGIN;
            frame.size.height -= 2.0 * MARGIN;

            let label = UILabel::initWithFrame(main_thread.alloc(), frame);
            label.setAutoresizingMask(
                UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
            );
            label.setNumberOfLines(0);
            label.setTextAlignment(NSTextAlignment::Center);
            TEXT.with(|text| {
                label.setText(text.get().map(|text| NSString::from_str(text)).as_deref());
            });
            view.addSubview(&label);
        }
        window.setRootViewController(Some(&controller));
        window.makeKeyAndVisible();
    }
}
