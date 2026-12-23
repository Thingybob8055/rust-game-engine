#!/bin/bash
# Starts the app in an iPhone simulator, takes a screenshot, and fails on a crash.
# Usage: run-in-simulator.sh <app> <output directory>
set -euo pipefail

app=$1
out=$2
bundle=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Info.plist")
mkdir -p "$out"

device=$(xcrun simctl list devices available --json | python3 -c '
import json, re, sys

phones = []
for runtime, devices in json.load(sys.stdin)["devices"].items():
    version = re.search(r"\.iOS-(27)-(\d+)", runtime)
    phones += [
        (int(version[2]), device["udid"])
        for device in devices
        if version and device["name"] == "iPhone 17"
    ]
if not phones:
    sys.exit("error: no iPhone 17 simulator with iOS 27")
print(max(phones)[1])
')
xcrun simctl list devices | grep "$device"
xcrun simctl bootstatus "$device" -b

started=$(date '+%Y-%m-%d %H:%M:%S')
marker=$(mktemp)
collect_logs() {
    xcrun simctl spawn "$device" log show --start "$started" --info --debug --style compact \
        --predicate 'process == "Gallery"' > "$out/app.log" || true
    find ~/Library/Logs/DiagnosticReports -name 'Gallery*' -newer "$marker" \
        -exec cp {} "$out/" \; || true
}
trap collect_logs EXIT

fail() {
    echo "error: $1" >&2
    collect_logs
    tail -80 "$out/app.log" >&2
    exit 1
}

xcrun simctl install "$device" "$app"
# Simulator apps are ordinary processes on the Mac, so `kill -0` can tell whether this one lives.
pid=$(xcrun simctl launch "$device" "$bundle" | sed 's/.*: //')
[ -n "$pid" ] || fail "the app did not start"

shows_gallery() {
    xcrun simctl io "$device" screenshot "$out/ios-simulator.png" 2> /dev/null
    python3 "$(dirname "$0")/../../../scripts/phone_screenshot.py" "$out/ios-simulator.png"
}

deadline=$((SECONDS + 120))
until shows_gallery > "$out/screen.txt" 2>&1; do
    kill -0 "$pid" || fail "the app exited"
    ((SECONDS < deadline)) || { cat "$out/screen.txt" >&2; fail "the gallery never appeared"; }
    sleep 2
done

sleep 20
kill -0 "$pid" || fail "the app exited"
shows_gallery || fail "the gallery disappeared"

collect_logs
if grep -E 'panicked at|Caught rendering error|DeviceLost|Validation Error' "$out/app.log" || compgen -G "$out/*.ips"; then
    fail "the app crashed or reported a GPU error"
fi
