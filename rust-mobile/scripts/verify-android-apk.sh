#!/usr/bin/env bash
set -euo pipefail
# Verify release/debug APK contains the exact staged Android arm64 native libs.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
apk=${1:?Usage: verify-android-apk.sh APK_PATH}
stage="$root/assets/android"
[[ -f "$apk" && -f "$stage/SHA256SUMS" ]] || { printf 'APK or staged asset manifest missing\n' >&2; exit 1; }
(cd "$stage" && sha256sum --check --status SHA256SUMS) || { printf 'Staged asset checksum mismatch\n' >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for lib in libonnxruntime.so libespeak-ng.so; do
  unzip -p "$apk" "lib/arm64-v8a/$lib" > "$tmp/$lib" || { printf 'APK does not contain arm64 %s\n' "$lib" >&2; exit 1; }
  if [[ "$lib" == libonnxruntime.so ]]; then expected="$stage/ort/$lib"; else expected="$stage/jni/arm64-v8a/$lib"; fi
  cmp -s "$expected" "$tmp/$lib" || { printf 'APK %s differs from the verified staged version\n' "$lib" >&2; exit 1; }
done
for asset in espeak-ng-data.zip espeak-ng-data.sha256; do
  unzip -p "$apk" "assets/$asset" > "$tmp/$asset" || { printf 'APK missing %s\n' "$asset" >&2; exit 1; }
  cmp -s "$stage/apk-assets/$asset" "$tmp/$asset" || { printf 'APK %s differs from staged version\n' "$asset" >&2; exit 1; }
done
unzip -p "$apk" 'assets/licenses/NotoNaskhArabic-OFL.txt' > "$tmp/NotoNaskhArabic-OFL.txt" || {
  printf 'APK missing Arabic font license\n' >&2; exit 1;
}
cmp -s "$root/apps/android/gradle/app/src/main/assets/licenses/NotoNaskhArabic-OFL.txt" "$tmp/NotoNaskhArabic-OFL.txt" || {
  printf 'APK Arabic font license differs from source notice\n' >&2; exit 1;
}
unzip -p "$apk" 'lib/arm64-v8a/libnarrator_android.so' > "$tmp/libnarrator_android.so" || {
  printf 'APK missing narrator native library\n' >&2; exit 1;
}
python3 - "$root/apps/android/assets/fonts/NotoNaskhArabic-Regular.ttf" "$tmp/libnarrator_android.so" <<'PY'
import sys
from pathlib import Path
font = Path(sys.argv[1]).read_bytes()
native = Path(sys.argv[2]).read_bytes()
if not font or font not in native:
    raise SystemExit('APK narrator library does not contain the exact bundled Arabic font')
PY
printf 'Verified staged checksums and exact ONNX Runtime, eSpeak library and voice-data assets in %s\n' "$apk"
printf 'Verified bundled Arabic font bytes and license in %s\n' "$apk"
python3 - "$apk" <<'PY'
import os, sys, zipfile
path = sys.argv[1]
with zipfile.ZipFile(path) as archive:
    live = sum(entry.compress_size for entry in archive.infolist())
overhead = os.path.getsize(path) - live
if overhead > 4 * 1024 * 1024:
    print(f'APK has {overhead / 1048576:.1f} MiB outside live compressed entries; this includes signing, ZIP metadata, padding and any obsolete incremental data.')
PY
