#!/bin/bash
# Fails unless every native library in an APK works on Android devices with 16 KB memory pages.
# Usage: check-page-size.sh <apk>    Needs ANDROID_HOME, and ANDROID_NDK_HOME for llvm-readelf.
set -euo pipefail

apk=$1
page=16384

# Uncompressed libraries are mapped straight from the APK, so their offset in it must be aligned.
zipalign=$(find "$ANDROID_HOME/build-tools" -name zipalign | sort -V | tail -1)
"$zipalign" -c -P 16 -v 4 "$apk" | grep -E 'lib/|Verification'

unpacked=$(mktemp -d)
trap 'rm -rf "$unpacked"' EXIT
unzip -q "$apk" 'lib/*' -d "$unpacked"

readelf=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-readelf)
libraries=0
while IFS= read -r library; do
    libraries=$((libraries + 1))
    alignments=$("$readelf" -lW "$library" | awk '$1 == "LOAD" { print $NF }')
    [ -n "$alignments" ] || { echo "error: no LOAD segment in $library" >&2; exit 1; }
    for alignment in $alignments; do
        if ((alignment < page)); then
            echo "error: ${library#"$unpacked"/} has a segment aligned to $alignment" >&2
            exit 1
        fi
    done
    echo "${library#"$unpacked"/}: LOAD segments aligned to ${alignments//$'\n'/, }"
done < <(find "$unpacked" -name '*.so')
((libraries > 0)) || { echo "error: no native library in $apk" >&2; exit 1; }
