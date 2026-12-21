#!/usr/bin/env bash
# Same-text product comparison on the local host. The web server must already
# serve the existing production app. Does not measure Android or sound quality.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$repo"
out=${1:?Usage: run-matched-host.sh NEW_OUTPUT_DIRECTORY}
if [[ -e "$out" ]]; then printf 'Output directory already exists: %s\n' "$out" >&2; exit 1; fi
mkdir -p "$out"
out=$(cd "$out" && pwd)
: "${BENCH_URL:?Set BENCH_URL to the running production app}"
: "${BENCH_CHROMIUM_PATH:?Set BENCH_CHROMIUM_PATH to the Chromium executable}"
: "${ORT_DYLIB_PATH:?Set ORT_DYLIB_PATH to a host ONNX Runtime shared library}"
build_id_path=${BENCH_BUILD_ID_PATH:-.next/BUILD_ID}
# This script measures the local host with TTS enabled, never an inherited
# remote-CDP or import-only configuration.
unset BENCH_CDP_URL BENCH_IMPORT_ONLY
text=${BENCH_TTS_TEXT:-'The lighthouse shines brightly.'}
model='rust-mobile/assets/android/models/leokani-tts-7m'
phonon='rust-mobile/assets/android/models/phonon-31m-en'
espeak='/usr/lib/x86_64-linux-gnu/libespeak-ng.so.1'
sources=(rust-mobile/benchmarks/web-baseline.mjs rust-mobile/benchmarks/validate-matched-host.mjs rust-mobile/crates/reader-tts/src/bin/context-speak.rs
  rust-mobile/crates/reader-tts/src/bin/phonon-benchmark.rs rust-mobile/crates/reader-tts/src/g2p_context.rs
  rust-mobile/crates/reader-tts/src/leokani.rs rust-mobile/target/release/context-speak
  rust-mobile/target/release/phonon-benchmark "$model/leokani-aligned.onnx" "$model/config.json"
  "$model/g2p/context.onnx" "$phonon/model.q8.gguf" "$phonon/config.json"
  "$phonon/default-voice.safetensors" "$phonon/tokenizer.json" "$ORT_DYLIB_PATH" "$espeak"
  "$BENCH_CHROMIUM_PATH" "$build_id_path" e2e/fixtures/sample.epub)
sha256sum "${sources[@]}" > "$out/hashes-before.txt"
printf '%s\n' "$text" > "$out/input.txt"
date -u '+%Y-%m-%dT%H:%M:%SZ' > "$out/started-utc.txt"
uname -a > "$out/uname.txt"
git rev-parse HEAD > "$out/git-head.txt"
git status --porcelain > "$out/git-status.txt"
node --version > "$out/node-version.txt"
"$BENCH_CHROMIUM_PATH" --version > "$out/chromium-version.txt"
rg -m1 'model name' /proc/cpuinfo > "$out/cpu.txt"
printf '%s\n' '1 web phonon leokani' '2 leokani web phonon' '3 phonon leokani web' > "$out/order.txt"
web() {
  printf '%s web ' "$1" >> "$out/load-before.txt"; cat /proc/loadavg >> "$out/load-before.txt"
  BENCH_TTS_TEXT="$text" node rust-mobile/benchmarks/web-baseline.mjs e2e/fixtures/sample.epub 1 > "$out/web-$1.json" 2> "$out/web-$1.stderr"
}
leokani() {
  printf '%s leokani ' "$1" >> "$out/load-before.txt"; cat /proc/loadavg >> "$out/load-before.txt"
  BENCH_REPEATS=3 rust-mobile/target/release/context-speak "$model/leokani-aligned.onnx" "$model/config.json" "$model/g2p" "$espeak" "$text" > "$out/leokani-$1.json" 2> "$out/leokani-$1.stderr"
}
phonon_run() {
  printf '%s phonon ' "$1" >> "$out/load-before.txt"; cat /proc/loadavg >> "$out/load-before.txt"
  BENCH_REPEATS=3 rust-mobile/target/release/phonon-benchmark "$phonon" "$text" > "$out/phonon-$1.json" 2> "$out/phonon-$1.stderr"
}
web 1
phonon_run 1
leokani 1
leokani 2
web 2
phonon_run 2
phonon_run 3
leokani 3
web 3
sha256sum "${sources[@]}" > "$out/hashes-after.txt"
date -u '+%Y-%m-%dT%H:%M:%SZ' > "$out/finished-utc.txt"
cmp "$out/hashes-before.txt" "$out/hashes-after.txt" || { printf '%s\n' 'Inputs changed during measurement; results invalid.' >&2; exit 1; }
node rust-mobile/benchmarks/validate-matched-host.mjs "$out" "$text"
printf '%s\n' 'Measurements complete; inspect notes and raw data before comparing.'
