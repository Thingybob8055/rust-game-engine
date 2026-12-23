# Gallery for iOS

A thin app around the [`gallery`](../gallery) library, for iPhone and iPad with iOS 16 or newer. Xcode runs `build-rust.sh`, which builds this crate with Cargo and puts the executable in the app.

Apps built with the iOS 27 SDK must adopt Apple's scene life cycle, or they do not launch. winit 0.30 does not support it, so `src/main.rs` adds the plugin `bevy_ios_app_delegate`. The plugin only acts if `Info.plist` contains `UIApplicationSceneManifest`; keep that entry.

## Run it on your iPhone

You need a Mac with Apple silicon and Xcode 27, a USB cable, and an Apple account. A free account works, but its apps stop opening after 7 days; run the steps from 6 again then.

1. Install Rust from <https://rustup.rs>, then add the iPhone target. Run this in the repository, so that it applies to the pinned toolchain:

   ```sh
   rustup target add aarch64-apple-ios
   ```

2. In Xcode, open **Settings > Accounts** (**Apple Accounts** in some versions) and add your Apple account.
3. Find your team ID. With a paid membership, it is on <https://developer.apple.com/account> under **Membership details**. With a free account, open **Keychain Access**, double-click your **Apple Development** certificate and read **Organizational Unit**. If you have no such certificate, create one in Xcode: **Settings > Accounts > Manage Certificates > + > Apple Development**.
4. Create `apps/gallery-ios/Signing.xcconfig`. Git ignores this file, so your team ID stays out of the repository. The bundle identifier must be one that nobody else has registered:

   ```
   DEVELOPMENT_TEAM = ABCDE12345
   PRODUCT_BUNDLE_IDENTIFIER = com.example.yourname.gallery
   ```

5. Connect the iPhone, unlock it and tap **Trust**. Then turn on **Settings > Privacy & Security > Developer Mode** on the iPhone and let it restart. If the switch is missing, open **Window > Devices and Simulators** in Xcode once while the phone is connected.
6. Open the project, choose your iPhone at the top of the window, and press **Run** (Command-R). The first build compiles all of Bevy, so it takes much longer than later ones.

   ```sh
   open apps/gallery-ios/gallery.xcodeproj
   ```

7. With a free account, the first launch is blocked. On the iPhone, open **Settings > General > VPN & Device Management**, tap your account and choose **Trust**, then press **Run** again.

The app should fill the whole screen, with no black strip. Bevy has [an open report](https://github.com/bevyengine/bevy/issues/26511) of black screens on real iPhones that never happen in the simulator. If you see one, copy the text from Xcode's console into the report.

## Run it in the simulator

```sh
rustup target add aarch64-apple-ios-sim
```

Choose a simulator instead of your iPhone in step 6. Signing is not needed.
