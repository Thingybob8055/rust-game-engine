#!/bin/sh
# Xcode's "Rust" build phase: builds the app's executable with Cargo and puts it in the app bundle.
set -eu

case "$PLATFORM_NAME" in
    iphoneos) target=aarch64-apple-ios ;;
    iphonesimulator) target=aarch64-apple-ios-sim ;;
    *)
        echo "error: unsupported platform $PLATFORM_NAME" >&2
        exit 1
        ;;
esac

case "$CONFIGURATION" in
    Debug) profile=dev directory=debug ;;
    *) profile=release directory=release ;;
esac

# Xcode puts its iOS toolchain first on PATH. Build scripts run on the Mac, and that toolchain's
# `cc` cannot link for it: https://github.com/rust-lang/rust/issues/80817
export PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$SRCROOT/../../target}"
cargo build --locked --package gallery-ios --target "$target" --profile "$profile"
mkdir -p "$TARGET_BUILD_DIR/$EXECUTABLE_FOLDER_PATH"
cp "$CARGO_TARGET_DIR/$target/$directory/gallery-ios" "$TARGET_BUILD_DIR/$EXECUTABLE_PATH"
