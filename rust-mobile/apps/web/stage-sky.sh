#!/usr/bin/env bash
set -euo pipefail
# Stages the original web Sky model and phonemizer for the Rust-backed reader.
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
model=${SKY_MODEL_DIR:-"$root/public/models/inflect/sky-v3"}
phonemizer=${SKY_PHONEMIZER_DIR:-"$root/node_modules/phonemizer"}
ort=${ORT_WEB_DIST:-"$root/node_modules/onnxruntime-web/dist"}
out=${SKY_STAGE_DIR:-"$here/vendor/sky"}
[[ ! -e "$out" ]] || { printf 'Destination already exists: %s\n' "$out" >&2; exit 1; }
check() { printf '%s  %s\n' "$2" "$1" | sha256sum -c --status || { printf 'Unexpected asset: %s\n' "$1" >&2; exit 1; }; }
check "$model/config.json" 9a1a4c62016ba36d7952e1472da9c772055119d479ab1d25c6570271bf232eb3
check "$model/symbols.json" 69d6d41a0b4e0392f897d3a186f3059f498c0ac16b9b411ec6fd428fc16e0de3
check "$model/onnx/duration.onnx" 24a79171f37c63123de067b87eb223dcc0d79dfa9ece5a05f4fe43a2de023af7
check "$model/onnx/decode.onnx" f812a3cc4af764a5c84dcc5660673bdbb5a0a8365e523466af67b2113c8c5526
check "$phonemizer/dist/phonemizer.js" 193481f474f7c1ea81df3195d18b45df8ef7254dbdccb3f193d60215c4897bec
check "$phonemizer/LICENSE" c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4
check "$ort/ort.wasm.bundle.min.mjs" cace3b98bee45c1c40ed04e07b984fb66012acacb702e6aecd9008239bf35e99
check "$ort/ort-wasm-simd-threaded.mjs" 90a557d15c02bac4504d95b67f431d8594635ed2a0a62a7f2cd83d090ff91d3e
check "$ort/ort-wasm-simd-threaded.wasm" 45eaee27761ad883742a8d4b8fce1538d60ce43b51adf1726fafccc59b8c1a15
mkdir -p "$(dirname "$out")"
stage=$(mktemp -d "$(dirname "$out")/.sky-stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cp "$model/config.json" "$model/symbols.json" "$model/onnx/duration.onnx" "$model/onnx/decode.onnx" "$stage/"
cp "$model/LICENSE" "$stage/MODEL-LICENSE"
cp "$model/THIRD_PARTY_NOTICES.md" "$stage/"
cp "$phonemizer/dist/phonemizer.js" "$stage/phonemizer.js"
cp "$phonemizer/LICENSE" "$stage/PHONEMIZER-LICENSE"
cp "$ort/ort.wasm.bundle.min.mjs" "$ort/ort-wasm-simd-threaded.mjs" "$ort/ort-wasm-simd-threaded.wasm" "$stage/"
(cd "$stage" && sha256sum config.json symbols.json duration.onnx decode.onnx phonemizer.js ort.wasm.bundle.min.mjs ort-wasm-simd-threaded.mjs ort-wasm-simd-threaded.wasm MODEL-LICENSE THIRD_PARTY_NOTICES.md PHONEMIZER-LICENSE > SHA256SUMS)
mv -T -n "$stage" "$out"
[[ ! -e "$stage" ]] || { printf 'Destination appeared during staging\n' >&2; exit 1; }
trap - EXIT
printf 'Staged Sky assets at %s\n' "$out"
