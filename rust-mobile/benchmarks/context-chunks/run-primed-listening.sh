#!/usr/bin/env bash
# Generate one matched-passage Leokani A/B pair; not a performance benchmark.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mobile=$(cd "$here/../.." && pwd)
model=${MODEL_DIR:-"$mobile/assets/android/models/leokani-tts-7m"}
out=${1:?Usage: run-primed-listening.sh OUTPUT_DIRECTORY}
: "${ORT_DYLIB_PATH:?Set ORT_DYLIB_PATH to a compatible ONNX Runtime shared library}"
mkdir -p "$out/separate" "$out/primed"
out=$(cd "$out" && pwd)
fixture="$mobile/benchmarks/fixtures/sentence-transitions.txt"
cargo +1.97.1 build --release --offline --manifest-path "$here/Cargo.toml" --bin context-chunk-benchmark
"$here/target/release/context-chunk-benchmark" "$model" "$model/g2p" "$fixture" "$out/separate" 1 > "$out/separate/result.json"
"$here/target/release/context-chunk-benchmark" "$model" "$model/g2p" "$fixture" "$out/primed" 2 primed > "$out/primed/result.json"
