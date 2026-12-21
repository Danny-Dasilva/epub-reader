#!/usr/bin/env bash
set -euo pipefail
# Build the exact dependencies for Android arm64 without altering app source.
# Usage: provision-android-assets.sh [--stage-jni]
# Requires ANDROID_NDK_HOME, Python with onnx==1.23.2, curl, unzip, cmake, git.
# ESPEAK_SOURCE can point to an existing checkout at the pinned revision.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
ndk=${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to Android NDK 27.1.12297006}
onnx_python=${ONNX_PYTHON:-python3}
stage="$root/assets/android"
espeak_revision=c644946a0f59c7d21a120d220aba475d6916e1f1
if [[ $# -gt 1 ]] || [[ $# -eq 1 && "$1" != "--stage-jni" ]]; then printf 'Usage: %s [--stage-jni]\n' "$0" >&2; exit 2; fi
"$onnx_python" -c 'import onnx; assert onnx.__version__ == "1.23.2", "install onnx==1.23.2 into ONNX_PYTHON environment"'
[[ -f "$ndk/build/cmake/android.toolchain.cmake" ]] || { printf 'Invalid Android NDK: %s\n' "$ndk" >&2; exit 1; }
printf '%s\n' 'Leokani model is CC BY-NC 4.0: NONCOMMERCIAL use only. eSpeak NG is GPL-3.0. See model and eSpeak license notices.'
mkdir -p "$stage/models" "$stage/ort"
"$root/scripts/download-ort-android.sh" "$stage/ort"
"$root/scripts/download-phonon.sh" "$stage/models/phonon-31m-en"
"$root/scripts/download-leokani.sh" "$stage/models/leokani-tts-7m"
"$root/scripts/download-g2p.sh" "$stage/models/leokani-tts-7m/g2p"
bash "$root/scripts/download-aligner.sh"
mkdir -p "$stage/models/wav2vec2-ctc"
# Keep the historical on-device name while using unsigned weights compatible
# with the CPU ConvInteger kernel. The signed source model, if present, is kept.
cp "$root/models/wav2vec2-ctc/model_uint8.onnx" "$stage/models/wav2vec2-ctc/model_int8.onnx"
cp "$root/models/wav2vec2-ctc/vocab.json" "$stage/models/wav2vec2-ctc/"
bash "$root/scripts/check-android-aligner-stage.sh" "$stage"
"$onnx_python" "$root/scripts/expose_leokani_durations.py" "$stage/models/leokani-tts-7m/leokani-tts-int8.onnx" "$stage/models/leokani-tts-7m/leokani-aligned.onnx"
printf '%s  %s\n' de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec "$stage/models/leokani-tts-7m/leokani-aligned.onnx" | sha256sum --check
source_dir=${ESPEAK_SOURCE:-"$stage/espeak-source"}
if [[ ! -d "$source_dir/.git" ]]; then
  [[ -z "${ESPEAK_SOURCE:-}" ]] || { printf 'ESPEAK_SOURCE is not a Git checkout: %s\n' "$source_dir" >&2; exit 1; }
  git init "$source_dir"
  git -C "$source_dir" remote add origin https://github.com/espeak-ng/espeak-ng.git
  git -C "$source_dir" fetch --depth 1 origin "$espeak_revision"
  git -C "$source_dir" checkout --detach FETCH_HEAD
fi
[[ -z "$(git -C "$source_dir" status --porcelain)" ]] || { printf 'eSpeak checkout has local modifications; use a clean checkout.\n' >&2; exit 1; }
"$root/scripts/build-espeak-android.sh" "$source_dir" "$ndk" "$stage/espeak-build"
mkdir -p "$stage/models/espeak-ng"
rm -rf "$stage/models/espeak-ng/espeak-ng-data.next"
cp -a "$stage/espeak-build/package/assets/espeak-ng-data" "$stage/models/espeak-ng/espeak-ng-data.next"
# Replace only the generated data directory, not any unrelated user files.
rm -rf "$stage/models/espeak-ng/espeak-ng-data"
mv "$stage/models/espeak-ng/espeak-ng-data.next" "$stage/models/espeak-ng/espeak-ng-data"
mkdir -p "$stage/jni/arm64-v8a" "$stage/licenses" "$stage/apk-assets"
"$onnx_python" "$root/scripts/create-espeak-asset.py" "$stage/models/espeak-ng/espeak-ng-data" "$stage/apk-assets/espeak-ng-data.zip"
cp "$stage/espeak-build/package/jni/arm64-v8a/libespeak-ng.so" "$stage/jni/arm64-v8a/"
cp "$stage/espeak-build/package/"COPYING* "$stage/licenses/"
printf '%s\n' 'Leokani 7M: CC BY-NC 4.0; noncommercial use only. https://huggingface.co/milliwattlabs/leokani-tts-7M' 'eSpeak NG: GPL-3.0 and additional notices; see included COPYING files and upstream source.' 'Leokani G2P by Milliwatt Labs (milliwattlabs.com): code MIT; models and lexicon CC BY 4.0; see upstream NOTICE at https://github.com/Milliwatt-Labs/leokani-g2p/blob/df8bc119c0b45bc8bf885b1f5f8a6c19f3dee82c/NOTICE.' 'Phonon 31m model: Apache-2.0; check voice terms separately. https://huggingface.co/gradium/phonon-31m-en' > "$stage/licenses/MODEL-NOTICES.txt"
(
  cd "$stage"
  sha256sum ort/onnxruntime-android-1.23.2.aar ort/libonnxruntime.so jni/arm64-v8a/libespeak-ng.so models/phonon-31m-en/* models/wav2vec2-ctc/* licenses/* apk-assets/* > SHA256SUMS
  find models/leokani-tts-7m models/espeak-ng/espeak-ng-data -type f -print0 | sort -z | xargs -0 sha256sum >> SHA256SUMS
)
if [[ ${1:-} == --stage-jni ]]; then
  jni="$root/apps/android/gradle/app/src/main/jniLibs/arm64-v8a"
  mkdir -p "$jni"
  cp "$stage/jni/arm64-v8a/libespeak-ng.so" "$jni/"
  apk_assets="$root/apps/android/gradle/app/src/main/assets"
  mkdir -p "$apk_assets"
  cp "$stage/apk-assets/espeak-ng-data.zip" "$stage/apk-assets/espeak-ng-data.sha256" "$apk_assets/"
  printf 'Staged eSpeak library for next APK build: %s\n' "$jni/libespeak-ng.so"
fi
printf 'Android artifacts prepared at %s; see rust-mobile/scripts/ANDROID-ASSETS.md for APK verification and adb provisioning.\n' "$stage"
