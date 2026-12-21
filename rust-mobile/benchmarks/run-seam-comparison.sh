#!/usr/bin/env bash
set -euo pipefail
# Run from repository root. WAVs remain local and are ignored by git.
# Environment variables allow the exact runtime/model locations to be supplied.
phonon_model=${PHONON_MODEL_DIR:-public/models/phonon/31m-en}
leokani_model=${LEOKANI_MODEL:-rust-mobile/models/leokani-tts-7m/leokani-aligned.onnx}
leokani_config=${LEOKANI_CONFIG:-rust-mobile/models/leokani-tts-7m/config.json}
espeak_lib=${ESPEAK_LIBRARY:?Set ESPEAK_LIBRARY to the path to libespeak-ng.so}
fixture=rust-mobile/benchmarks/fixtures/sentence-transitions.txt
results=${SEAM_RESULTS_DIR:-rust-mobile/benchmarks/results/seams}
cargo build --offline --release --manifest-path rust-mobile/Cargo.toml -p reader-tts --bin seam-benchmark
mkdir -p "$results/leokani" "$results/phonon"
rust-mobile/target/release/seam-benchmark leokani "$leokani_model" "$leokani_config" "$espeak_lib" "$fixture" "$results/leokani" > "$results/leokani.json"
rust-mobile/target/release/seam-benchmark phonon "$phonon_model" "$fixture" "$results/phonon" > "$results/phonon.json"
for model in leokani phonon; do
  python3 rust-mobile/benchmarks/analyze_seams.py "$results/$model/sentence-01.wav" "$results/$model/sentence-02.wav" "$results/$model/sentence-03.wav" "$results/$model/sentence-04.wav" > "$results/$model-seams.json"
done
sha256sum "$fixture"
