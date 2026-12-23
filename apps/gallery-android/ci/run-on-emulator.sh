#!/bin/bash
# Installs the APK on the running emulator, starts it, takes a screenshot, and fails on a crash.
# Usage: run-on-emulator.sh <apk> <output directory>
set -euo pipefail

apk=$1
out=$2
package=io.github.thingybob8055.gallery
mkdir -p "$out"

collect_logs() {
    adb logcat -d -b main,system,crash > "$out/logcat.txt" || true
    adb shell cmd gpu vkjson > "$out/vulkan.json" || true
    adb shell dumpsys activity exit-info "$package" > "$out/exit-info.txt" || true
}
trap collect_logs EXIT

fail() {
    echo "error: $1" >&2
    adb logcat -d -b main,crash | grep -E 'RustStdoutStderr|AndroidRuntime|DEBUG|wgpu|bevy|gallery|vulkan' | tail -80 >&2 || true
    exit 1
}

echo "Android API level $(adb shell getprop ro.build.version.sdk), page size $(adb shell getconf PAGE_SIZE)"

adb install -r "$apk"
# Otherwise Android covers the first full-screen app with an explanation of how to leave it.
adb shell settings put secure immersive_mode_confirmations confirmed
adb logcat -c
adb shell am start -W -n "$package/.MainActivity"

shows_gallery() {
    adb exec-out screencap -p > "$out/android-emulator.png"
    python3 "$(dirname "$0")/../../../scripts/phone_screenshot.py" "$out/android-emulator.png"
}

deadline=$((SECONDS + 120))
until shows_gallery > "$out/screen.txt" 2>&1; do
    ((SECONDS < deadline)) || { cat "$out/screen.txt" >&2; fail "the gallery never appeared"; }
    sleep 2
done
pid=$(adb shell pidof "$package") || fail "the app exited"

sleep 20
[ "$(adb shell pidof "$package" || true)" = "$pid" ] || fail "the app crashed or restarted"
shows_gallery || fail "the gallery disappeared"

adb logcat -d -b main,system,crash > "$out/logcat.txt"
if grep -E "panicked at|Caught rendering error|DeviceLost|Validation Error|Fatal signal|FATAL EXCEPTION|ANR in $package" "$out/logcat.txt"; then
    fail "the log reports a crash or a GPU error"
fi
adb shell dumpsys activity activities | grep -E 'topResumedActivity=.*'"$package" ||
    fail "the app is not in the foreground"
