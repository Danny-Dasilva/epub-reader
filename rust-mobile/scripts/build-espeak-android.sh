#!/usr/bin/env bash
set -euo pipefail
# Builds eSpeak NG 1.53 for arm64 and compiles matching voice data on the host.
# eSpeak NG is GPL-3.0; observe its source distribution and license requirements.
# Usage: build-espeak-android.sh /path/to/espeak-ng /path/to/android-ndk OUTPUT_DIR
source_dir=${1:?path to espeak-ng source checkout required}
ndk=${2:?path to Android NDK required}
out=${3:?output directory required}
expected=c644946a0f59c7d21a120d220aba475d6916e1f1
actual=$(git -C "$source_dir" rev-parse HEAD)
if [[ "$actual" != "$expected" ]]; then
  printf 'Expected espeak-ng revision %s, got %s\n' "$expected" "$actual" >&2
  exit 1
fi
mkdir -p "$out"
out=$(cd "$out" && pwd)
cmake -S "$source_dir" -B "$out/host-build" -DCMAKE_BUILD_TYPE=Release -DENABLE_TESTS=OFF -DUSE_LIBPCAUDIO=OFF -DUSE_LIBSONIC=OFF -DUSE_MBROLA=OFF -DUSE_ASYNC=OFF
cmake --build "$out/host-build" --target data --parallel "${BUILD_JOBS:-4}"
cmake -S "$source_dir" -B "$out/android-build" -DCMAKE_TOOLCHAIN_FILE="$ndk/build/cmake/android.toolchain.cmake" -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-26 -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON '-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384' -DBUILD_SHARED_LIBS=ON -DCOMPILE_INTONATIONS=OFF -DENABLE_TESTS=OFF -DUSE_LIBPCAUDIO=OFF -DUSE_LIBSONIC=OFF -DUSE_MBROLA=OFF -DUSE_ASYNC=OFF -DCMAKE_BUILD_TYPE=Release
cmake --build "$out/android-build" --target espeak-ng --parallel "${BUILD_JOBS:-4}"
mkdir -p "$out/package/jni/arm64-v8a" "$out/package/assets"
cp "$out/android-build/src/libespeak-ng/libespeak-ng.so" "$out/package/jni/arm64-v8a/"
strip_tool=$(find "$ndk/toolchains/llvm/prebuilt" -name llvm-strip -print -quit)
[[ -n "$strip_tool" ]] || { printf 'NDK llvm-strip not found\n' >&2; exit 1; }
"$strip_tool" --strip-unneeded "$out/package/jni/arm64-v8a/libespeak-ng.so"
cp -a "$out/host-build/espeak-ng-data" "$out/package/assets/"
cp "$source_dir/COPYING" "$source_dir/COPYING.APACHE" "$source_dir/COPYING.BSD2" "$source_dir/COPYING.UCD" "$out/package/"
printf 'Built Android library and matching data in %s/package\n' "$out"
