#!/usr/bin/env bash
set -euo pipefail
# Installed phones refuse an update with another key, package or older version,
# so check all three before publishing. Usage: verify-android-release.sh APK VERSION
apk=${1:?APK path required}
version=${2:?version required}
certificate=5b17773b86a092463d1007debe22db68019e68ecac6dd31f1b9055e16219a237
tools=$(ls -d "${ANDROID_HOME:?}"/build-tools/* | sort -V | tail -1)
IFS=. read -r major minor build <<< "$version"
code=$((major * 10000000 + minor * 100000 + build))
badging=$("$tools/aapt2" dump badging "$apk")
grep -q "^package: name='app.narrator.reader' versionCode='$code' versionName='$version'" <<< "$badging" || { printf 'Wrong package or version\n' >&2; exit 1; }
if grep -q '^application-debuggable' <<< "$badging"; then printf 'APK is debuggable\n' >&2; exit 1; fi
"$tools/apksigner" verify --print-certs "$apk" | grep -q "certificate SHA-256 digest: $certificate" || { printf 'Wrong signing key\n' >&2; exit 1; }
contents=$(unzip -l "$apk")
for file in lib/arm64-v8a/{libnarrator_android,libespeak-ng,libonnxruntime}.so assets/espeak-ng-data.zip \
  assets/mesm-tts/heart-v4.pdn assets/paradee-8m-v1.3/paradee_int8.onnx assets/kale-tts-1-nano/kale-tts-1-nano.onnx assets/sky-v3/onnx/decode.onnx; do
  grep -q " $file$" <<< "$contents" || { printf 'APK is missing %s\n' "$file" >&2; exit 1; }
done
printf 'Verified Narrator %s (%s)\n' "$version" "$code"
