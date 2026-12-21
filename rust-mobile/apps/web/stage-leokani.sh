#!/usr/bin/env bash
set -euo pipefail
# Optional local assets, never fetched automatically. This refuses to replace
# an existing staged voice; choose a fresh output when comparing builds.
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
espeak=${LEOKANI_ESPEAK_DIR:?Set LEOKANI_ESPEAK_DIR to a verified pinned eSpeak WASM build}
source=${ESPEAK_SRC:?Set ESPEAK_SRC to the pinned eSpeak source checkout}
model=${LEOKANI_MODEL_DIR:-"$root/rust-mobile/models/leokani-tts-7m"}
ort=${ORT_WEB_DIST:-"$root/node_modules/onnxruntime-web/dist"}
out=${LEOKANI_STAGE_DIR:-"$here/vendor/leokani"}
[[ ! -e "$out" ]] || { printf '%s\n' "Destination already exists: $out" >&2; exit 1; }
[[ $(git -C "$source" rev-parse HEAD) == c644946a0f59c7d21a120d220aba475d6916e1f1 ]] || { printf '%s\n' 'Unexpected eSpeak source revision' >&2; exit 1; }
check() { printf '%s  %s\n' "$2" "$1" | sha256sum -c --status || { printf '%s\n' "Unexpected asset: $1" >&2; exit 1; }; }
check "$model/config.json" 9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff
check "$model/leokani-aligned.onnx" de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec
# The smaller English-only data package can silently omit other scripts.
# Only the full-data build used in the cross-script check is accepted here.
check "$espeak/espeak-probe.mjs" 7ebb41095aebcbb54603f920062cade66af3953240717a20ee1ca62606dbca37
check "$espeak/espeak-probe.wasm" 2dc22d580b377ffe5718836b8e5cbac8f8827ac7dd473b6f87e0ddd35562dcc6
check "$ort/ort.wasm.bundle.min.mjs" cace3b98bee45c1c40ed04e07b984fb66012acacb702e6aecd9008239bf35e99
check "$ort/ort-wasm-simd-threaded.mjs" 90a557d15c02bac4504d95b67f431d8594635ed2a0a62a7f2cd83d090ff91d3e
check "$ort/ort-wasm-simd-threaded.wasm" 45eaee27761ad883742a8d4b8fce1538d60ce43b51adf1726fafccc59b8c1a15
mkdir -p "$(dirname "$out")"
stage=$(mktemp -d "$(dirname "$out")/.leokani-stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cp "$model/config.json" "$model/leokani-aligned.onnx" "$stage/"
cp "$espeak/espeak-probe.mjs" "$espeak/espeak-probe.wasm" "$stage/"
cp "$ort/ort.wasm.bundle.min.mjs" "$ort/ort-wasm-simd-threaded.mjs" "$ort/ort-wasm-simd-threaded.wasm" "$stage/"
cp "$root/rust-mobile/prototypes/leokani-web-probe/espeak/frontend.mjs" "$stage/"
cp "$source/COPYING" "$stage/ESPEAK-COPYING"
cp "$source/COPYING.APACHE" "$source/COPYING.BSD2" "$source/COPYING.UCD" "$stage/"
( cd "$stage" && sha256sum config.json leokani-aligned.onnx espeak-probe.mjs espeak-probe.wasm frontend.mjs ort.wasm.bundle.min.mjs ort-wasm-simd-threaded.mjs ort-wasm-simd-threaded.wasm ESPEAK-COPYING COPYING.APACHE COPYING.BSD2 COPYING.UCD > SHA256SUMS )
mv -T -n "$stage" "$out"
[[ ! -e "$stage" ]] || { printf '%s\n' 'Destination appeared during staging' >&2; exit 1; }
trap - EXIT
printf 'Staged Leokani assets at %s\n' "$out"
