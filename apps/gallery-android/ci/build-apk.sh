#!/bin/bash
# Builds a debug APK in CI and checks it.
# Usage: build-apk.sh <arm64-v8a|x86_64> <output file>
set -euo pipefail

abi=$1
apk=$(realpath "$2")
cd "$(dirname "$0")/.."

ndk=$(sed -n "s/.*ndkVersion = '\(.*\)'/\1/p" app/build.gradle)
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "ndk;$ndk" > /dev/null
case "$abi" in
    arm64-v8a) rustup target add aarch64-linux-android ;;
    x86_64) rustup target add x86_64-linux-android ;;
esac
cargo install cargo-ndk --version 4.1.2 --locked

./gradlew --no-daemon assembleDebug -Pabi="$abi"
mv app/build/outputs/apk/debug/app-debug.apk "$apk"
ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$ndk" ci/check-page-size.sh "$apk"
