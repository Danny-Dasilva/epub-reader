#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mobile=$(cd "$here/../.." && pwd)
models=${MODEL_DIR:-"$mobile/assets/android/models"}
out=${1:?Usage: run.sh OUTPUT_DIRECTORY (set ORT_DYLIB_PATH and optionally MODEL_DIR)}
mkdir -p "$out"
out=$(cd "$out" && pwd)
: "${ORT_DYLIB_PATH:?Set ORT_DYLIB_PATH to a compatible ONNX Runtime shared library}"
cargo +1.97.1 build --release --manifest-path "$here/Cargo.toml" --bins
for round in 1 2 3; do
  case "$round" in 1) order='1 2 3';; 2) order='2 3 1';; 3) order='3 1 2';; esac
  for count in $order; do
    for fixture in lighthouse numbers; do
      case "$fixture" in lighthouse) input="$mobile/benchmarks/fixtures/sentence-transitions.txt";; numbers) input="$mobile/benchmarks/fixtures/sentence-transitions-numbers.txt";; esac
      for voice in leokani phonon; do
        run="$out/$voice-$fixture-$count-$round"; mkdir -p "$run"
        if [[ $voice == leokani ]]; then
          "$here/target/release/context-chunk-benchmark" "$models/leokani-tts-7m" "$models/leokani-tts-7m/g2p" "$input" "$run" "$count" > "$run/result.json"
        else
          "$here/target/release/phonon-ab" "$models/phonon-31m-en" "$input" "$run" "$count" > "$run/result.json"
        fi
        python3 "$mobile/benchmarks/analyze_seams.py" "$run"/chunk-*.wav > "$run/seams.json"
      done
    done
  done
done
