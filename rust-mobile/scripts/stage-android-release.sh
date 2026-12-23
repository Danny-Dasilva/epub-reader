#!/usr/bin/env bash
set -euo pipefail
# Fetch and build everything the APK bundles: the Mesm, Paradee, Kale and Sky
# voices and eSpeak NG. Voices that the app downloads itself are left out.
# Requires ANDROID_NDK_HOME, curl, cmake, git and python3.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
stage="$root/assets/android"
main="$root/apps/android/gradle/app/src/main"
bash "$root/scripts/download-mesm.sh"
bash "$stage/download-paradee.sh"
bash "$stage/download-kale.sh"
bash "$root/scripts/download-sky.sh"

revision=c644946a0f59c7d21a120d220aba475d6916e1f1
package="$stage/espeak-build/package"
if [[ ! -f "$package/jni/arm64-v8a/libespeak-ng.so" || ! -d "$package/assets/espeak-ng-data" ]]; then
  source="$stage/espeak-source"
  if [[ ! -d "$source/.git" ]]; then
    git init --quiet "$source"
    git -C "$source" fetch --quiet --depth 1 https://github.com/espeak-ng/espeak-ng.git "$revision"
    git -C "$source" checkout --quiet --detach FETCH_HEAD
  fi
  bash "$root/scripts/build-espeak-android.sh" "$source" "${ANDROID_NDK_HOME:?}" "$stage/espeak-build"
fi
mkdir -p "$main/jniLibs/arm64-v8a" "$main/assets"
cp "$package/jni/arm64-v8a/libespeak-ng.so" "$main/jniLibs/arm64-v8a/"
python3 "$root/scripts/create-espeak-asset.py" "$package/assets/espeak-ng-data" "$main/assets/espeak-ng-data.zip"
