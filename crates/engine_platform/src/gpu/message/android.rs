use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bevy::android::ANDROID_APP;
use bevy::android::android_activity::{AndroidApp, MainEvent, PollEvent};
use bevy::log::error;
use jni::objects::{JObject, JString};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};

const ADVICE: &str = "This app needs Vulkan 1.1 or newer, which this device does not offer. \
    A system update may add it.";
const CLOSE: &str = "Close";

/// `None` until Android's UI thread has opened the dialog.
type Dialog = Arc<Mutex<Option<Global<JObject<'static>>>>>;

enum Progress {
    Waiting,
    Open,
    Closed,
}

pub(super) fn show(title: &str, details: &str) {
    let Some(app) = ANDROID_APP.get() else {
        error!("Could not show the message, because Bevy did not start this app");
        return;
    };

    let dialog = Dialog::default();
    let progress = Arc::new(Mutex::new(Progress::Waiting));
    on_ui_thread(app, &progress, {
        let dialog = dialog.clone();
        let title = title.to_owned();
        let text = format!("{ADVICE}\n\n{details}");
        move |env, activity| {
            let opened = open_dialog(env, activity, &title, &text)?;
            *lock(&dialog) = Some(opened);
            Ok(Progress::Open)
        }
    });

    // Android stops an app that leaves its events unread, so keep reading them. Returning ends
    // `android_main`, and that closes the activity.
    let mut destroyed = false;
    while !destroyed && !matches!(*lock(&progress), Progress::Closed) {
        app.poll_events(Some(Duration::from_millis(200)), |event| match event {
            PollEvent::Main(MainEvent::Destroy) => destroyed = true,
            PollEvent::Timeout if matches!(*lock(&progress), Progress::Open) => {
                let dialog = dialog.clone();
                on_ui_thread(app, &progress, move |env, _| {
                    let dialog = lock(&dialog);
                    let Some(dialog) = dialog.as_ref() else {
                        return Ok(Progress::Closed);
                    };
                    let showing = env
                        .call_method(dialog, jni_str!("isShowing"), jni_sig!("()Z"), &[])?
                        .z()?;
                    Ok(if showing {
                        Progress::Open
                    } else {
                        Progress::Closed
                    })
                });
            }
            _ => {}
        });
    }
}

/// Runs `job` on Android's UI thread, the only one that may touch a dialog. An error closes
/// the message, so that the app ends instead of showing nothing.
fn on_ui_thread(
    app: &AndroidApp,
    progress: &Arc<Mutex<Progress>>,
    job: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<Progress> + Send + 'static,
) {
    let progress = progress.clone();
    let activity_owner = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        // SAFETY: `android-activity` keeps the pointer to the process's only Java VM.
        let vm = unsafe { JavaVM::from_raw(activity_owner.vm_as_ptr().cast()) };
        let result = vm.attach_current_thread(|env| {
            let activity = activity_owner.activity_as_ptr().cast();
            // SAFETY: the activity's global reference is valid while `activity_owner` lives,
            // and `Cast` only borrows it.
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&activity) }?;
            job(env, &activity)
        });
        *lock(&progress) = result.unwrap_or_else(|error| {
            error!("Could not show the message: {error}");
            Progress::Closed
        });
    }));
}

fn open_dialog(
    env: &mut Env,
    activity: &JObject,
    title: &str,
    text: &str,
) -> jni::errors::Result<Global<JObject<'static>>> {
    let title = JString::new(env, title)?;
    let text = JString::new(env, text)?;
    let close = JString::new(env, CLOSE)?;
    let no_listener = JObject::null();

    let builder = env.new_object(
        jni_str!("android/app/AlertDialog$Builder"),
        jni_sig!("(Landroid/content/Context;)V"),
        &[activity.into()],
    )?;
    env.call_method(
        &builder,
        jni_str!("setTitle"),
        jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;"),
        &[(&title).into()],
    )?;
    env.call_method(
        &builder,
        jni_str!("setMessage"),
        jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;"),
        &[(&text).into()],
    )?;
    env.call_method(
        &builder,
        jni_str!("setPositiveButton"),
        jni_sig!(
            "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"
        ),
        &[(&close).into(), (&no_listener).into()],
    )?;
    let dialog = env
        .call_method(
            &builder,
            jni_str!("show"),
            jni_sig!("()Landroid/app/AlertDialog;"),
            &[],
        )?
        .l()?;
    env.new_global_ref(dialog)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
