#!/usr/bin/env bash
set -euo pipefail
# ONNX Runtime Android 1.23.2; same native version targeted by ort 2.0.0-rc.11.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
dest=${1:-"$root/assets/android/ort"}
url=https://repo.maven.apache.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/1.23.2/onnxruntime-android-1.23.2.aar
aar_hash=82048d1f462218adae4ba76477089ab0ba76093d84f733540066db1a8ba6b827
lib_hash=e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302
mkdir -p "$dest"
aar="$dest/onnxruntime-android-1.23.2.aar"
if ! [[ -f "$aar" ]] || ! printf '%s  %s\n' "$aar_hash" "$aar" | sha256sum -c --status; then
  temp=$(mktemp "$dest/.download.XXXXXX")
  if ! curl --fail --location --retry 3 "$url" --output "$temp" || ! printf '%s  %s\n' "$aar_hash" "$temp" | sha256sum -c --status; then rm -f "$temp"; printf 'ORT AAR download or checksum failed\n' >&2; exit 1; fi
  mv -f "$temp" "$aar"
fi
unzip -p "$aar" jni/arm64-v8a/libonnxruntime.so > "$dest/libonnxruntime.so.part"
if ! printf '%s  %s\n' "$lib_hash" "$dest/libonnxruntime.so.part" | sha256sum -c --status; then rm -f "$dest/libonnxruntime.so.part"; printf 'ORT native library checksum failed\n' >&2; exit 1; fi
mv -f "$dest/libonnxruntime.so.part" "$dest/libonnxruntime.so"
printf 'Verified ORT AAR and arm64 shared library at %s\n' "$dest"
