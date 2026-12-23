#!/bin/bash
# Fails unless the app was linked for iOS 16 or newer with an iOS 27 SDK.
# iOS reads the SDK version from the executable to decide whether the app must adopt scenes.
# Usage: check-build.sh <app> <IOS|IOSSIMULATOR>
set -euo pipefail

build=$(xcrun vtool -show-build "$1/Gallery")
echo "$build"
grep -Eq "platform $2\$" <<< "$build"
grep -Eq 'minos 16\.0$' <<< "$build"
grep -Eq 'sdk 27\.' <<< "$build"
/usr/libexec/PlistBuddy -c 'Print :UIApplicationSceneManifest' "$1/Info.plist"
