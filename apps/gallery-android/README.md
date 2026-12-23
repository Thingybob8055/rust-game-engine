# Gallery for Android

A thin app around the [`gallery`](../gallery) library, for devices with Android 8.0 (API level 26) or newer and Vulkan 1.1. Gradle runs `cargo ndk`, which builds this crate as `libgallery_android.so`, and packages it with a `GameActivity`.

## Install the build from CI on your phone

You need a phone with a 64-bit ARM processor, which almost every phone sold since 2017 has.

1. On GitHub, open **Actions > Android**, choose a finished run and download the artifact `gallery-android-arm64`. You must be signed in to GitHub. Unzip it to get `gallery-android-arm64.apk`.
2. Copy the APK to the phone and open it there. Android asks you to allow the app that opened it, such as Files, to install unknown apps. Allow it, go back, and tap **Install**.
3. Open **Engine gallery**.

If Android reports a conflict with an installed version, uninstall the old one first. Every CI run signs with a new throwaway debug key, and Android only updates an app that has the same key.

## Build it yourself

1. Install [Android Studio](https://developer.android.com/studio), which includes the Android SDK and Java. In its **SDK Manager**, install **Android SDK Platform 36**, and under **SDK Tools**, with **Show Package Details** on, **NDK 29.0.14206865**.
2. Install Rust from <https://rustup.rs>, then the target and `cargo-ndk`. Run this in the repository, so that it applies to the pinned toolchain:

   ```sh
   rustup target add aarch64-linux-android
   cargo install cargo-ndk --version 4.1.2 --locked
   ```

3. Tell Gradle where the SDK and Java are. These are the default paths on macOS; on Linux they are `~/Android/Sdk` and `jbr` in the folder of Android Studio:

   ```sh
   export ANDROID_HOME=~/Library/Android/sdk
   export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
   ```

4. On the phone, open **Settings > About phone** and tap **Build number** seven times. Then turn on **USB debugging** in **Developer options**, connect the phone by USB and accept its question.
5. Build, install and start the app:

   ```sh
   cd apps/gallery-android
   ./gradlew installDebug
   "$ANDROID_HOME/platform-tools/adb" shell am start -n io.github.thingybob8055.gallery/.MainActivity
   ```

6. If something goes wrong, save the log and attach it to the report:

   ```sh
   "$ANDROID_HOME/platform-tools/adb" logcat -d > gallery-log.txt
   ```

For an emulator on an Intel or AMD computer, run `rustup target add x86_64-linux-android` and add `-Pabi=x86_64` to the Gradle command.
